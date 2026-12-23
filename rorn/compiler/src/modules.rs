use crate::ast::Program;
use crate::{lexer, parser::Parser};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleUnit {
    pub path: PathBuf,
    pub name: String,
    pub program: Program,
    pub exports: HashSet<String>,
    pub crate_exports: HashSet<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Project {
    pub root: PathBuf,
    pub program: Program,
    pub modules: Vec<ModuleUnit>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModuleError(pub String);

impl std::fmt::Display for ModuleError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ModuleError {}

#[derive(Debug, Clone)]
struct RegistryPackage {
    version: String,
    path: String,
    sha256: String,
}

struct Loader {
    root_dir: PathBuf,
    lock_path: Option<PathBuf>,
    stack: Vec<PathBuf>,
    units: Vec<ModuleUnit>,
    names: HashMap<String, usize>,
    import_requests: Vec<(PathBuf, String, String)>,
    registry_cache: HashMap<String, usize>,
}

pub fn load_project(root_source: impl AsRef<Path>, lock_file: Option<&Path>) -> Result<Project, ModuleError> {
    let root_source = root_source.as_ref();
    let root_dir = std::env::current_dir()
        .map_err(|error| ModuleError(format!("cannot resolve working directory: {}", error)))?;
    let root_path = confined_path(&root_dir, root_source)?;
    let lock_path = match lock_file {
        Some(path) => Some(confined_path(&root_dir, path)?),
        None => {
            let default = root_dir.join("registry_local/rorn.lock.json");
            default
                .is_file()
                .then(|| confined_path(&root_dir, Path::new("registry_local/rorn.lock.json")))
                .transpose()?
        }
    };

    let mut loader = Loader {
        root_dir: root_dir.clone(),
        lock_path,
        stack: Vec::new(),
        units: Vec::new(),
        names: HashMap::new(),
        import_requests: Vec::new(),
        registry_cache: HashMap::new(),
    };
    loader.visit(&root_path, "crate")?;
    loader.load_registry_imports()?;
    loader.check_import_visibility()?;

    loader.units.sort_by(|left, right| {
        normalized_path(&left.path).cmp(&normalized_path(&right.path))
    });
    let mut statements = Vec::new();
    for unit in &loader.units {
        statements.extend(unit.program.statements.clone());
    }
    let program = Program { statements };
    Ok(Project {
        root: root_path,
        program,
        modules: loader.units,
    })
}

impl Loader {
    fn visit(&mut self, path: &Path, module_name: &str) -> Result<usize, ModuleError> {
        let path = confined_path(&self.root_dir, path)?;
        if let Some(position) = self.stack.iter().position(|item| item == &path) {
            let mut cycle = self.stack[position..]
                .iter()
                .map(|item| normalized_path(item))
                .collect::<Vec<_>>();
            cycle.push(normalized_path(&path));
            return Err(ModuleError(format!(
                "module import cycle detected: {}",
                cycle.join(" -> ")
            )));
        }
        if let Some(index) = self.names.get(module_name) {
            if self.units[*index].path == path {
                return Ok(*index);
            }
            return Err(ModuleError(format!(
                "module name '{}' is declared by both '{}' and '{}'",
                module_name,
                self.units[*index].path.display(),
                path.display()
            )));
        }
        let source = fs::read_to_string(&path)
            .map_err(|error| ModuleError(format!("failed to read '{}': {}", path.display(), error)))?;
        self.stack.push(path.clone());
        let (clean_source, declarations, imports, exports, crate_exports) =
            scan_source(&source, &path)?;
        let tokens = lexer::tokenize(&clean_source).map_err(|error| {
            ModuleError(format!("{}: {}", path.display(), error))
        })?;
        let program = Parser::new(tokens)
            .parse_program()
            .map_err(|error| ModuleError(format!("{}: {}", path.display(), error)))?;
        let index = self.units.len();
        self.units.push(ModuleUnit {
            path: path.clone(),
            name: module_name.to_string(),
            program,
            exports,
            crate_exports,
        });
        self.names.insert(module_name.to_string(), index);
        for import in imports {
            self.import_requests
                .push((path.clone(), module_name.to_string(), import));
        }
        for child in declarations {
            let child_path = find_module_file(path.parent().unwrap_or(&self.root_dir), &child)?;
            self.visit(&child_path, &child)?;
        }
        self.stack.pop();
        Ok(index)
    }

    fn load_registry_imports(&mut self) -> Result<(), ModuleError> {
        let mut request_index = 0;
        while request_index < self.import_requests.len() {
            let (requester, _, import) = self.import_requests[request_index].clone();
            request_index += 1;
            let parts = import.split("::").collect::<Vec<_>>();
            if parts.first() != Some(&"registry") {
                continue;
            }
            if parts.len() < 3 {
                return Err(ModuleError(format!(
                    "{}: registry import must be `use registry::PACKAGE::symbol;`",
                    requester.display()
                )));
            }
            let package = parts[1];
            if self.registry_cache.contains_key(package) {
                continue;
            }
            let index = parse_registry_modules(&self.root_dir.join("registry_local/index.json"))?;
            let lock_path = self.lock_path.as_deref().ok_or_else(|| {
                ModuleError(
                    "registry import requires an offline lockfile; no default lockfile exists"
                        .to_string(),
                )
            })?;
            let lock = parse_lock_packages(lock_path)?;
            let locked = lock.get(package).ok_or_else(|| {
                ModuleError(format!("offline lock has no package '{}'", package))
            })?;
            let indexed = index.get(package).ok_or_else(|| {
                ModuleError(format!("offline registry index has no package '{}'", package))
            })?;
            if indexed.0 != locked.version || indexed.1 != locked.path {
                return Err(ModuleError(format!(
                    "offline lock/index mismatch for package '{}'",
                    package
                )));
            }
            let package_path = confined_path(&self.root_dir, Path::new(&locked.path))?;
            let bytes = fs::read(&package_path).map_err(|error| {
                ModuleError(format!(
                    "cannot read locked package '{}': {}",
                    package_path.display(),
                    error
                ))
            })?;
            let actual_hash = sha256_hex(&bytes);
            if actual_hash != locked.sha256 {
                return Err(ModuleError(format!(
                    "SHA-256 mismatch for package '{}': expected {}, got {}",
                    package, locked.sha256, actual_hash
                )));
            }
            if indexed.2.as_deref() != Some(actual_hash.as_str()) {
                return Err(ModuleError(format!(
                    "SHA-256 mismatch between registry index and lock for package '{}'",
                    package
                )));
            }
            let module_index = self.visit(&package_path, package)?;
            self.registry_cache.insert(package.to_string(), module_index);
        }
        Ok(())
    }

    fn check_import_visibility(&self) -> Result<(), ModuleError> {
        let mut imported_by_path = HashMap::<PathBuf, HashSet<String>>::new();
        for (requester, requester_name, import) in &self.import_requests {
            let parts = import.split("::").collect::<Vec<_>>();
            if parts.first() == Some(&"registry") {
                let package = parts.get(1).ok_or_else(|| {
                    ModuleError(format!("{}: malformed registry import", requester.display()))
                })?;
                let symbol = parts.last().expect("nonempty path");
                let index = self.registry_cache.get(*package).ok_or_else(|| {
                    ModuleError(format!("offline package '{}' was not loaded", package))
                })?;
                let target = &self.units[*index];
                if !target.exports.contains(*symbol) {
                    return Err(ModuleError(format!(
                        "{}: private item '{}' cannot be imported from registry package '{}'",
                        requester.display(),
                        symbol,
                        package
                    )));
                }
                imported_by_path
                    .entry(requester.clone())
                    .or_default()
                    .insert((*symbol).to_string());
                continue;
            }
            if parts.len() < 2 {
                return Err(ModuleError(format!(
                    "{}: import must name a module and item (`use module::item;`)",
                    requester.display()
                )));
            }
            let module = parts[0];
            let symbol = parts.last().expect("nonempty path");
            let index = self.names.get(module).ok_or_else(|| {
                ModuleError(format!(
                    "{}: imported module '{}' is not declared",
                    requester.display(),
                    module
                ))
            })?;
            let target = &self.units[*index];
            if !target.exports.contains(*symbol) && !target.crate_exports.contains(*symbol) {
                return Err(ModuleError(format!(
                    "{}: private item '{}' cannot be imported from module '{}' (used by '{}')",
                    requester.display(),
                    symbol,
                    module,
                    requester_name
                )));
            }
            imported_by_path
                .entry(requester.clone())
                .or_default()
                .insert((*symbol).to_string());
        }

        for unit in &self.units {
            let imported = imported_by_path.get(&unit.path);
            let mut calls = HashSet::new();
            for statement in &unit.program.statements {
                collect_statement_calls(statement, &mut calls);
            }
            for name in calls {
                let owner = self.units.iter().find(|candidate| {
                    candidate.path != unit.path
                        && candidate.program.statements.iter().any(|statement| {
                            matches!(statement, crate::ast::Stmt::FnDecl { name: defined, .. } if defined == &name)
                        })
                });
                if let Some(owner) = owner {
                    if !imported.is_some_and(|items| items.contains(&name)) {
                        if !owner.exports.contains(&name)
                            && !owner.crate_exports.contains(&name)
                        {
                            return Err(ModuleError(format!(
                                "{}: private item '{}' cannot be accessed across module boundaries",
                                unit.path.display(),
                                name
                            )));
                        }
                        return Err(ModuleError(format!(
                            "{}: cross-module item '{}' must be imported with `use module::{};`",
                            unit.path.display(),
                            name,
                            name
                        )));
                    }
                }
            }
        }
        Ok(())
    }
}

fn collect_statement_calls(statement: &crate::ast::Stmt, calls: &mut HashSet<String>) {
    use crate::ast::Stmt;
    match statement {
        Stmt::FnDecl { body, .. } | Stmt::ImplDecl { methods: body, .. } => {
            for inner in body {
                collect_statement_calls(inner, calls);
            }
        }
        Stmt::VarDecl { value, .. }
        | Stmt::Expr(value)
        | Stmt::Return(Some(value))
        | Stmt::Break {
            value: Some(value), ..
        } => collect_expression_calls(value, calls),
        Stmt::If {
            condition,
            then_body,
            else_body,
            ..
        } => {
            collect_expression_calls(condition, calls);
            for inner in then_body.iter().chain(else_body) {
                collect_statement_calls(inner, calls);
            }
        }
        Stmt::IfLet {
            value,
            then_body,
            else_body,
            ..
        } => {
            collect_expression_calls(value, calls);
            for inner in then_body.iter().chain(else_body) {
                collect_statement_calls(inner, calls);
            }
        }
        Stmt::While {
            condition, body, ..
        } => {
            collect_expression_calls(condition, calls);
            for inner in body {
                collect_statement_calls(inner, calls);
            }
        }
        Stmt::Loop { body, .. } | Stmt::Block { body, .. } => {
            for inner in body {
                collect_statement_calls(inner, calls);
            }
        }
        Stmt::For {
            iterator, body, ..
        } => {
            collect_expression_calls(iterator, calls);
            for inner in body {
                collect_statement_calls(inner, calls);
            }
        }
        Stmt::TraitDecl { .. }
        | Stmt::StructDecl { .. }
        | Stmt::EnumDecl { .. }
        | Stmt::Return(None)
        | Stmt::Break { value: None, .. }
        | Stmt::Continue { .. } => {}
    }
}

fn collect_expression_calls(expression: &crate::ast::Expr, calls: &mut HashSet<String>) {
    use crate::ast::Expr;
    match expression {
        Expr::Located { expr, .. } | Expr::Try(expr) => collect_expression_calls(expr, calls),
        Expr::Call { callee, args } => {
            calls.insert(callee.clone());
            for argument in args {
                collect_expression_calls(argument, calls);
            }
        }
        Expr::Binary { left, right, .. } => {
            collect_expression_calls(left, calls);
            collect_expression_calls(right, calls);
        }
        Expr::Range { start, end, .. } => {
            collect_expression_calls(start, calls);
            collect_expression_calls(end, calls);
        }
        Expr::Tuple(items) => {
            for item in items {
                collect_expression_calls(item, calls);
            }
        }
        Expr::Match { scrutinee, arms } => {
            collect_expression_calls(scrutinee, calls);
            for arm in arms {
                if let Some(guard) = &arm.guard {
                    collect_expression_calls(guard, calls);
                }
                collect_expression_calls(&arm.body, calls);
            }
        }
        Expr::Closure { body, .. } => collect_expression_calls(body, calls),
        Expr::Int(_) | Expr::Str(_) | Expr::Ident(_) => {}
    }
}

fn scan_source(
    source: &str,
    path: &Path,
) -> Result<
    (
        String,
        Vec<String>,
        Vec<String>,
        HashSet<String>,
        HashSet<String>,
    ),
    ModuleError,
> {
    let mut clean = String::new();
    let mut modules = Vec::new();
    let mut imports = Vec::new();
    let mut exports = HashSet::new();
    let mut crate_exports = HashSet::new();
    for line in source.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("mod ") {
            let name = rest.trim_end_matches(';').trim();
            validate_identifier(name).map_err(|error| {
                ModuleError(format!("{}: {}", path.display(), error))
            })?;
            modules.push(name.to_string());
            clean.push('\n');
        } else if let Some(rest) = trimmed.strip_prefix("use ") {
            let import = rest.trim_end_matches(';').trim();
            if import.split("::").any(|part| validate_identifier(part).is_err()) {
                return Err(ModuleError(format!(
                    "{}: invalid import path '{}'",
                    path.display(),
                    import
                )));
            }
            imports.push(import.to_string());
            clean.push('\n');
        } else {
            let mut code = line.to_string();
            let visibility = if trimmed.starts_with("pub(crate) ") {
                1
            } else if trimmed.starts_with("pub ") {
                2
            } else {
                0
            };
            if let Some(rest) = trimmed.strip_prefix("pub(crate) ") {
                code = replace_prefix(&code, "pub(crate) ", rest);
            } else if let Some(rest) = trimmed.strip_prefix("pub ") {
                code = replace_prefix(&code, "pub ", rest);
            }
            if visibility != 0 {
                if let Some(name) = declaration_name(trimmed) {
                    if visibility == 2 {
                        exports.insert(name);
                    } else {
                        crate_exports.insert(name);
                    }
                }
            }
            clean.push_str(&code);
            clean.push('\n');
        }
    }
    Ok((clean, modules, imports, exports, crate_exports))
}

fn replace_prefix(line: &str, prefix: &str, rest: &str) -> String {
    let indentation = line.len() - line.trim_start().len();
    format!("{}{}{}", &line[..indentation], " ".repeat(prefix.len()), rest)
}

fn declaration_name(line: &str) -> Option<String> {
    let mut words = line.split_whitespace();
    let first = words.next()?;
    let declaration = if first == "pub" {
        words.next()?
    } else if first == "pub(crate)" {
        words.next()?
    } else {
        return None;
    };
    if matches!(declaration, "f" | "struct" | "enum" | "trait") {
        let name = words
            .next()?
            .split(|ch| ch == '<' || ch == '(')
            .next()?
            .trim_matches(|ch: char| !ch.is_ascii_alphanumeric() && ch != '_');
        if !name.is_empty() {
            return Some(name.to_string());
        }
    }
    None
}

fn validate_identifier(name: &str) -> Result<(), &'static str> {
    let mut chars = name.chars();
    if !chars.next().is_some_and(|ch| ch == '_' || ch.is_ascii_alphabetic())
        || !chars.all(|ch| ch == '_' || ch.is_ascii_alphanumeric())
    {
        return Err("invalid module/import identifier");
    }
    Ok(())
}

fn find_module_file(parent: &Path, name: &str) -> Result<PathBuf, ModuleError> {
    let flat = parent.join(format!("{}.ror", name));
    if flat.is_file() {
        return Ok(flat);
    }
    let nested = parent.join(name).join("mod.ror");
    if nested.is_file() {
        return Ok(nested);
    }
    Err(ModuleError(format!(
        "module '{}' not found (tried '{}' and '{}')",
        name,
        flat.display(),
        nested.display()
    )))
}

fn confined_path(root: &Path, path: &Path) -> Result<PathBuf, ModuleError> {
    if !path.is_absolute()
        && path
            .components()
            .any(|part| matches!(part, Component::ParentDir | Component::RootDir | Component::Prefix(_)))
    {
        return Err(ModuleError(format!(
            "path '{}' must be relative and cannot traverse outside the repository",
            path.display()
        )));
    }
    let joined = if path.is_absolute() {
        path.to_path_buf()
    } else {
        root.join(path)
    };
    let canonical_root = root.canonicalize().map_err(|error| {
        ModuleError(format!("cannot resolve repository root: {}", error))
    })?;
    let canonical_path = joined.canonicalize().map_err(|error| {
        ModuleError(format!("cannot resolve '{}': {}", joined.display(), error))
    })?;
    if !canonical_path.starts_with(&canonical_root) {
        return Err(ModuleError(format!(
            "path '{}' resolves outside the repository root",
            path.display()
        )));
    }
    Ok(canonical_path)
}

fn normalized_path(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

fn parse_registry_modules(
    path: &Path,
) -> Result<HashMap<String, (String, String, Option<String>)>, ModuleError> {
    let text = fs::read_to_string(path)
        .map_err(|error| ModuleError(format!("cannot read registry index '{}': {}", path.display(), error)))?;
    parse_json_objects(&text, "modules")
        .into_iter()
        .map(|object| {
            let name = json_string(&object, "name")?;
            let version = json_string(&object, "version")?;
            let package_path = json_string(&object, "path")?;
            let sha256 = json_string_optional(&object, "sha256");
            Ok((name, (version, package_path, sha256)))
        })
        .collect()
}

fn parse_lock_packages(path: &Path) -> Result<HashMap<String, RegistryPackage>, ModuleError> {
    let text = fs::read_to_string(path)
        .map_err(|error| ModuleError(format!("cannot read offline lock '{}': {}", path.display(), error)))?;
    parse_json_objects(&text, "packages")
        .into_iter()
        .map(|object| {
            let name = json_string(&object, "name")?;
            let package = RegistryPackage {
                version: json_string(&object, "version")?,
                path: json_string(&object, "path")?,
                sha256: json_string(&object, "sha256")?,
            };
            if package.sha256.len() != 64 || !package.sha256.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                return Err(ModuleError(format!("invalid SHA-256 digest for locked package '{}'", name)));
            }
            Ok((name, package))
        })
        .collect()
}

fn parse_json_objects(text: &str, key: &str) -> Vec<String> {
    let Some(key_at) = text.find(&format!("\"{}\"", key)) else {
        return Vec::new();
    };
    let Some(array_start) = text[key_at..].find('[').map(|offset| key_at + offset) else {
        return Vec::new();
    };
    let mut objects = Vec::new();
    let bytes = text.as_bytes();
    let mut depth = 0usize;
    let mut object_start = None;
    let mut in_string = false;
    let mut escaped = false;
    for (index, byte) in bytes.iter().enumerate().skip(array_start + 1) {
        if in_string {
            if escaped {
                escaped = false;
            } else if *byte == b'\\' {
                escaped = true;
            } else if *byte == b'"' {
                in_string = false;
            }
            continue;
        }
        match *byte {
            b'"' => in_string = true,
            b'{' => {
                if depth == 0 {
                    object_start = Some(index);
                }
                depth += 1;
            }
            b'}' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    if let Some(start) = object_start.take() {
                        objects.push(text[start..=index].to_string());
                    }
                }
            }
            b']' if depth == 0 => break,
            _ => {}
        }
    }
    objects
}

fn json_string(object: &str, key: &str) -> Result<String, ModuleError> {
    let key = format!("\"{}\"", key);
    let start = object.find(&key).ok_or_else(|| {
        ModuleError(format!("JSON entry missing required field {}", key))
    })? + key.len();
    let tail = object[start..].trim_start();
    let tail = tail.strip_prefix(':').ok_or_else(|| {
        ModuleError(format!("invalid JSON field {}", key))
    })?.trim_start();
    let tail = tail.strip_prefix('"').ok_or_else(|| {
        ModuleError(format!("JSON field {} must be a string", key))
    })?;
    let end = tail.find('"').ok_or_else(|| {
        ModuleError(format!("unterminated JSON string field {}", key))
    })?;
    Ok(tail[..end].to_string())
}

fn json_string_optional(object: &str, key: &str) -> Option<String> {
    json_string(object, key).ok()
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    const INITIAL: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
        0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];
    const K: [u32; 64] = [
        0x428a2f98,0x71374491,0xb5c0fbcf,0xe9b5dba5,0x3956c25b,0x59f111f1,0x923f82a4,0xab1c5ed5,
        0xd807aa98,0x12835b01,0x243185be,0x550c7dc3,0x72be5d74,0x80deb1fe,0x9bdc06a7,0xc19bf174,
        0xe49b69c1,0xefbe4786,0x0fc19dc6,0x240ca1cc,0x2de92c6f,0x4a7484aa,0x5cb0a9dc,0x76f988da,
        0x983e5152,0xa831c66d,0xb00327c8,0xbf597fc7,0xc6e00bf3,0xd5a79147,0x06ca6351,0x14292967,
        0x27b70a85,0x2e1b2138,0x4d2c6dfc,0x53380d13,0x650a7354,0x766a0abb,0x81c2c92e,0x92722c85,
        0xa2bfe8a1,0xa81a664b,0xc24b8b70,0xc76c51a3,0xd192e819,0xd6990624,0xf40e3585,0x106aa070,
        0x19a4c116,0x1e376c08,0x2748774c,0x34b0bcb5,0x391c0cb3,0x4ed8aa4a,0x5b9cca4f,0x682e6ff3,
        0x748f82ee,0x78a5636f,0x84c87814,0x8cc70208,0x90befffa,0xa4506ceb,0xbef9a3f7,0xc67178f2,
    ];
    let mut message = bytes.to_vec();
    let bit_len = (message.len() as u64).wrapping_mul(8);
    message.push(0x80);
    while message.len() % 64 != 56 {
        message.push(0);
    }
    message.extend_from_slice(&bit_len.to_be_bytes());
    let mut hash = INITIAL;
    for block in message.chunks_exact(64) {
        let mut words = [0u32; 64];
        for (index, chunk) in block.chunks_exact(4).enumerate() {
            words[index] = u32::from_be_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
        }
        for index in 16..64 {
            let s0 = words[index - 15].rotate_right(7)
                ^ words[index - 15].rotate_right(18) ^ (words[index - 15] >> 3);
            let s1 = words[index - 2].rotate_right(17)
                ^ words[index - 2].rotate_right(19) ^ (words[index - 2] >> 10);
            words[index] = words[index - 16]
                .wrapping_add(s0).wrapping_add(words[index - 7]).wrapping_add(s1);
        }
        let mut state = hash;
        for index in 0..64 {
            let s1 = state[4].rotate_right(6) ^ state[4].rotate_right(11) ^ state[4].rotate_right(25);
            let choose = (state[4] & state[5]) ^ (!state[4] & state[6]);
            let temp1 = state[7].wrapping_add(s1).wrapping_add(choose)
                .wrapping_add(K[index]).wrapping_add(words[index]);
            let s0 = state[0].rotate_right(2) ^ state[0].rotate_right(13) ^ state[0].rotate_right(22);
            let majority = (state[0] & state[1]) ^ (state[0] & state[2]) ^ (state[1] & state[2]);
            let temp2 = s0.wrapping_add(majority);
            state = [temp1.wrapping_add(temp2), state[0], state[1], state[2],
                state[3].wrapping_add(temp1), state[4], state[5], state[6]];
        }
        for index in 0..8 {
            hash[index] = hash[index].wrapping_add(state[index]);
        }
    }
    hash.iter().map(|word| format!("{:08x}", word)).collect()
}

#[cfg(test)]
mod tests {
    use super::sha256_hex;

    #[test]
    fn sha256_matches_known_vectors() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }
}
