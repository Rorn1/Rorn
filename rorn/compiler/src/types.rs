use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TyId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DefId(pub u32);

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Type {
    Unit,
    Bool,
    I32,
    I64,
    F32,
    F64,
    Str,
    Bytes,
    Struct(DefId, Vec<TyId>),
    Enum(DefId, Vec<TyId>),
    Tuple(Vec<TyId>),
    Fn(Vec<TyId>, TyId),
    GenericParam(u32),
    InferVar(u32),
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DefinitionKind {
    Struct,
    Enum,
}

#[derive(Debug, Clone)]
pub struct TypeStore {
    types: Vec<Type>,
    interned: HashMap<Type, TyId>,
    definitions: HashMap<String, (DefId, DefinitionKind)>,
    arities: HashMap<String, usize>,
    names: Vec<String>,
}

impl Default for TypeStore {
    fn default() -> Self {
        let mut store = Self {
            types: Vec::new(),
            interned: HashMap::new(),
            definitions: HashMap::new(),
            arities: HashMap::new(),
            names: Vec::new(),
        };
        store.register_definition("Option", DefinitionKind::Enum, 1);
        store.register_definition("Result", DefinitionKind::Enum, 2);
        store
    }
}

impl TypeStore {
    pub fn intern(&mut self, ty: Type) -> TyId {
        if let Some(id) = self.interned.get(&ty) {
            return *id;
        }
        let id = TyId(self.types.len() as u32);
        self.types.push(ty.clone());
        self.interned.insert(ty, id);
        id
    }

    pub fn get(&self, id: TyId) -> &Type {
        &self.types[id.0 as usize]
    }

    pub fn unit(&mut self) -> TyId {
        self.intern(Type::Unit)
    }

    pub fn error(&mut self) -> TyId {
        self.intern(Type::Error)
    }

    pub fn infer_var(&mut self, index: u32) -> TyId {
        self.intern(Type::InferVar(index))
    }

    pub fn register_struct(&mut self, name: &str) -> DefId {
        self.register_struct_with_arity(name, 0)
    }

    pub fn register_enum(&mut self, name: &str) -> DefId {
        self.register_enum_with_arity(name, 0)
    }

    pub fn register_struct_with_arity(&mut self, name: &str, arity: usize) -> DefId {
        self.register_definition(name, DefinitionKind::Struct, arity)
    }

    pub fn register_enum_with_arity(&mut self, name: &str, arity: usize) -> DefId {
        self.register_definition(name, DefinitionKind::Enum, arity)
    }

    fn register_definition(
        &mut self,
        name: &str,
        kind: DefinitionKind,
        arity: usize,
    ) -> DefId {
        if let Some((id, _)) = self.definitions.get(name) {
            return *id;
        }
        let id = DefId(self.names.len() as u32);
        self.names.push(name.to_string());
        self.definitions.insert(name.to_string(), (id, kind));
        self.arities.insert(name.to_string(), arity);
        id
    }

    pub fn has_definition(&self, name: &str) -> bool {
        self.definitions.contains_key(name)
    }

    pub fn definition_id(&self, name: &str) -> Option<DefId> {
        self.definitions.get(name).map(|(id, _)| *id)
    }

    pub fn enum_type(&mut self, name: &str, args: Vec<TyId>) -> Option<TyId> {
        let (id, kind) = self.definitions.get(name).copied()?;
        (kind == DefinitionKind::Enum).then(|| self.intern(Type::Enum(id, args)))
    }

    pub fn parse_name(
        &mut self,
        name: &str,
        generic_names: &[String],
    ) -> Result<TyId, String> {
        let trimmed = name.trim();
        if let Some(index) = generic_names.iter().position(|generic| generic == trimmed) {
            return Ok(self.intern(Type::GenericParam(index as u32)));
        }
        if let Some(ty) = match trimmed {
            "unit" | "()" => Some(Type::Unit),
            "b" | "bool" => Some(Type::Bool),
            "i32" => Some(Type::I32),
            "i" | "i64" => Some(Type::I64),
            "f32" => Some(Type::F32),
            "f64" => Some(Type::F64),
            "s" | "str" => Some(Type::Str),
            "bytes" => Some(Type::Bytes),
            _ => None,
        } {
            return Ok(self.intern(ty));
        }

        let (base, args) = split_generic_name(trimmed)?;
        let parsed_args = args
            .iter()
            .map(|arg| self.parse_name(arg, generic_names))
            .collect::<Result<Vec<_>, _>>()?;
        if base == "Fn" && !parsed_args.is_empty() {
            let mut signature = parsed_args;
            let return_type = signature.pop().unwrap();
            return Ok(self.intern(Type::Fn(signature, return_type)));
        }
        let Some((def_id, kind)) = self.definitions.get(base).copied() else {
            return Err(format!("unknown type '{}'", base));
        };
        let expected_arity = self.arities.get(base).copied().unwrap_or_default();
        if parsed_args.len() != expected_arity {
            return Err(format!(
                "type '{}' expects {} type arguments, found {}",
                base,
                expected_arity,
                parsed_args.len()
            ));
        }
        let ty = match kind {
            DefinitionKind::Struct => Type::Struct(def_id, parsed_args),
            DefinitionKind::Enum => Type::Enum(def_id, parsed_args),
        };
        Ok(self.intern(ty))
    }

    pub fn name_of(&self, id: DefId) -> Option<&str> {
        self.names.get(id.0 as usize).map(String::as_str)
    }

    pub fn display(&self, id: TyId) -> String {
        match self.get(id) {
            Type::Unit => "unit".into(),
            Type::Bool => "bool".into(),
            Type::I32 => "i32".into(),
            Type::I64 => "i64".into(),
            Type::F32 => "f32".into(),
            Type::F64 => "f64".into(),
            Type::Str => "str".into(),
            Type::Bytes => "bytes".into(),
            Type::Struct(def, args) | Type::Enum(def, args) => {
                let name = self.name_of(*def).unwrap_or("<type>");
                if args.is_empty() {
                    name.to_string()
                } else {
                    format!(
                        "{}<{}>",
                        name,
                        args.iter()
                            .map(|arg| self.display(*arg))
                            .collect::<Vec<_>>()
                            .join(",")
                    )
                }
            }
            Type::Fn(args, ret) => format!(
                "fn({}) -> {}",
                args.iter()
                    .map(|arg| self.display(*arg))
                    .collect::<Vec<_>>()
                    .join(","),
                self.display(*ret)
            ),
            Type::Tuple(items) => format!(
                "({})",
                items
                    .iter()
                    .map(|item| self.display(*item))
                    .collect::<Vec<_>>()
                    .join(",")
            ),
            Type::GenericParam(index) => format!("T{}", index),
            Type::InferVar(index) => format!("?{}", index),
            Type::Error => "<error>".into(),
        }
    }
}

fn split_generic_name(input: &str) -> Result<(&str, Vec<&str>), String> {
    let Some(open) = input.find('<') else {
        return Ok((input, Vec::new()));
    };
    if !input.ends_with('>') {
        return Err(format!("malformed generic type '{}'", input));
    }
    let base = input[..open].trim();
    let inner = &input[open + 1..input.len() - 1];
    let mut args = Vec::new();
    let mut depth = 0usize;
    let mut start = 0usize;
    for (index, ch) in inner.char_indices() {
        match ch {
            '<' => depth += 1,
            '>' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                args.push(inner[start..index].trim());
                start = index + 1;
            }
            _ => {}
        }
    }
    if start < inner.len() {
        args.push(inner[start..].trim());
    }
    if args.iter().any(|arg| arg.is_empty()) {
        return Err(format!("malformed generic type '{}'", input));
    }
    Ok((base, args))
}