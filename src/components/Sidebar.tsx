import { CheckSquare, Code2, FileText, LayoutGrid } from 'lucide-react';
import type { ViewId } from '../types';

interface SidebarProps {
  activeView: ViewId;
  onSelectView: (view: ViewId) => void;
  totalFiles: number;
  emptyFileCount: number;
  workflowCount: number;
  phaseScriptCount: number;
}

const NAV_ITEMS: Array<{ id: ViewId; label: string; icon: typeof LayoutGrid }> = [
  { id: 'overview', label: 'Overview', icon: LayoutGrid },
  { id: 'compiler', label: 'Compiler', icon: Code2 },
  { id: 'files', label: 'Code & Files', icon: FileText },
  { id: 'verification', label: 'Verification', icon: CheckSquare },
];

export function Sidebar({
  activeView,
  onSelectView,
  totalFiles,
  emptyFileCount,
  workflowCount,
  phaseScriptCount,
}: SidebarProps) {
  return (
    <aside className="w-full md:w-60 md:h-screen md:sticky md:top-0 shrink-0 bg-white border-b md:border-b-0 md:border-r border-slate-200 flex flex-col justify-between">
      <div className="p-5">
        <div className="flex items-center justify-between md:block mb-4 md:mb-8">
          <button
            type="button"
            onClick={() => onSelectView('overview')}
            className="text-xl font-semibold tracking-tight text-slate-900 whitespace-nowrap shrink-0 cursor-pointer focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-teal-700 rounded"
          >
            Rorn
          </button>
          <p className="text-xs text-slate-500 mt-0.5 hidden md:block">Local workspace workbench</p>
        </div>

        <nav className="flex md:flex-col gap-1 overflow-x-auto" aria-label="Workspace navigation">
          {NAV_ITEMS.map(({ id, label, icon: Icon }) => {
            const active = activeView === id;
            return (
              <button
                key={id}
                type="button"
                onClick={() => onSelectView(id)}
                className={`flex items-center gap-2.5 px-3 py-2.5 md:py-2 rounded-lg text-sm font-medium transition-colors whitespace-nowrap shrink-0 cursor-pointer min-h-[40px] focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-teal-700 ${
                  active
                    ? 'bg-slate-900 text-white'
                    : 'text-slate-600 hover:bg-slate-100 hover:text-slate-900'
                }`}
              >
                <Icon className="w-4 h-4 shrink-0" aria-hidden="true" />
                <span>{label}</span>
              </button>
            );
          })}
        </nav>
      </div>

      <div className="hidden md:block p-5 border-t border-slate-200 text-xs text-slate-600 space-y-2">
        <div className="flex items-center justify-between">
          <span>Workspace files</span>
          <span className="font-mono tabular-nums text-slate-900">{totalFiles}</span>
        </div>
        <div className="flex items-center justify-between">
          <span>Empty files</span>
          <span className={`font-mono tabular-nums ${emptyFileCount > 0 ? 'text-amber-700 font-medium' : 'text-slate-900'}`}>
            {emptyFileCount}
          </span>
        </div>
        <div className="flex items-center justify-between">
          <span>CI workflows</span>
          <span className="font-mono tabular-nums text-slate-900">{workflowCount}</span>
        </div>
        <div className="flex items-center justify-between">
          <span>Phase runners</span>
          <span className="font-mono tabular-nums text-slate-900">{phaseScriptCount}</span>
        </div>
      </div>
    </aside>
  );
}
