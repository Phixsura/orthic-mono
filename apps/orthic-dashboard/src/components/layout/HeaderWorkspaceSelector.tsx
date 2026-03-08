import { useState, useRef, useEffect } from 'react';
import { useTranslation } from 'react-i18next';
import { useQueryClient } from '@tanstack/react-query';
import { cn } from '@/lib/utils';
import { useAuthStore } from '@/stores/auth';
import {
  ChevronDown,
  User,
  Users,
  FolderKanban,
  Check,
  Loader2,
  Plus,
  Circle,
  AlertCircle,
  X,
} from 'lucide-react';
import { Workspace } from '@/api/auth';
import { CreateWorkspaceDialog } from './CreateWorkspaceDialog';

const workspaceTypeIcon = {
  personal: User,
  team: Users,
  project: FolderKanban,
};

interface HeaderWorkspaceSelectorProps {
  className?: string;
}

export function HeaderWorkspaceSelector({ className }: HeaderWorkspaceSelectorProps) {
  const { t } = useTranslation();
  const queryClient = useQueryClient();
  const { workspaces, currentWorkspace, switchWorkspace, switchError, clearSwitchError } =
    useAuthStore();
  const [dropdownOpen, setDropdownOpen] = useState(false);
  const [switching, setSwitching] = useState(false);
  const [createDialogOpen, setCreateDialogOpen] = useState(false);
  const [showError, setShowError] = useState(false);
  const dropdownRef = useRef<HTMLDivElement>(null);

  // Show error toast when switch fails
  useEffect(() => {
    if (switchError) {
      setShowError(true);
      const timer = setTimeout(() => {
        setShowError(false);
        clearSwitchError();
      }, 5000);
      return () => clearTimeout(timer);
    }
  }, [switchError, clearSwitchError]);

  // Close dropdown when clicking outside
  useEffect(() => {
    const handleClickOutside = (event: MouseEvent) => {
      if (dropdownRef.current && !dropdownRef.current.contains(event.target as Node)) {
        setDropdownOpen(false);
      }
    };

    if (dropdownOpen) {
      document.addEventListener('mousedown', handleClickOutside);
    }
    return () => document.removeEventListener('mousedown', handleClickOutside);
  }, [dropdownOpen]);

  const handleSwitch = async (workspace: Workspace) => {
    if (workspace.id === currentWorkspace?.id) {
      setDropdownOpen(false);
      return;
    }

    setSwitching(true);
    const success = await switchWorkspace(workspace.id);
    setSwitching(false);

    if (success) {
      setDropdownOpen(false);
      // Invalidate workspace-scoped queries
      queryClient.invalidateQueries({ queryKey: ['providers'] });
      queryClient.invalidateQueries({ queryKey: ['routes'] });
      queryClient.invalidateQueries({ queryKey: ['api-keys'] });
      queryClient.invalidateQueries({ queryKey: ['usage'] });
      queryClient.invalidateQueries({ queryKey: ['logs'] });
      queryClient.invalidateQueries({ queryKey: ['chat-logs'] });
    }
  };

  if (workspaces.length === 0) {
    return null;
  }

  const Icon = currentWorkspace
    ? workspaceTypeIcon[currentWorkspace.workspace_type]
    : FolderKanban;

  return (
    <div ref={dropdownRef} className={cn('relative', className)}>
      {/* Breadcrumb Style Trigger */}
      <button
        onClick={() => setDropdownOpen(!dropdownOpen)}
        disabled={switching}
        className={cn(
          'flex items-center gap-2 text-sm transition-all rounded-xl px-3 py-2',
          'hover:bg-white/5',
          switching && 'opacity-50 cursor-not-allowed'
        )}
      >
        {/* Workspace Label */}
        <span className="text-sm text-slate-500">{t('header.workspace')}</span>
        <span className="text-slate-600">/</span>

        {/* Current Workspace */}
        <div className="flex items-center gap-2">
          {switching ? (
            <Loader2 className="h-4 w-4 animate-spin text-purple-400" />
          ) : (
            <Icon className="h-4 w-4 text-slate-400" />
          )}
          <span className="font-medium text-white">
            {currentWorkspace?.name || t('workspace.selectWorkspace')}
          </span>
        </div>

        {/* Status Badge */}
        <div className="flex items-center gap-1.5 px-2 py-0.5 rounded-full text-[10px] font-semibold uppercase tracking-wider bg-emerald-500/10 text-emerald-400 border border-emerald-500/20">
          <Circle className="h-1.5 w-1.5 fill-current" />
          {t('common.active')}
        </div>

        {/* Chevron */}
        <ChevronDown
          className={cn(
            'h-4 w-4 transition-transform text-slate-500',
            dropdownOpen && 'rotate-180'
          )}
        />
      </button>

      {/* Dropdown Menu */}
      {dropdownOpen && (
        <div className="absolute top-full left-0 mt-2 min-w-[260px] rounded-2xl py-2 shadow-2xl z-50 border border-white/10 bg-[#0f0f15]/95 backdrop-blur-xl">
          {/* Dropdown Header */}
          <div className="px-4 py-2 border-b border-white/5">
            <p className="text-xs font-medium uppercase tracking-wider text-slate-500">
              {t('workspace.switchWorkspace')}
            </p>
          </div>

          {/* Workspace List */}
          <div className="py-1 max-h-[280px] overflow-y-auto custom-scrollbar">
            {workspaces.map((workspace) => {
              const WsIcon = workspaceTypeIcon[workspace.workspace_type] || FolderKanban;
              const isSelected = currentWorkspace?.id === workspace.id;

              return (
                <button
                  key={workspace.id}
                  onClick={() => handleSwitch(workspace)}
                  disabled={switching}
                  className={cn(
                    'flex w-full items-center gap-3 px-4 py-2.5 text-left text-sm transition-colors',
                    'hover:bg-white/5',
                    isSelected && 'bg-white/5'
                  )}
                >
                  <div
                    className={cn(
                      'flex h-9 w-9 items-center justify-center rounded-xl border',
                      isSelected
                        ? 'bg-gradient-to-br from-purple-500/20 to-blue-500/20 border-purple-500/30'
                        : 'bg-white/5 border-white/10'
                    )}
                  >
                    <WsIcon
                      className={cn(
                        'h-4 w-4',
                        isSelected ? 'text-purple-400' : 'text-slate-500'
                      )}
                    />
                  </div>
                  <div className="flex-1 min-w-0">
                    <p className={cn('font-medium truncate', isSelected ? 'text-white' : 'text-slate-300')}>
                      {workspace.name}
                    </p>
                    <p className="text-xs capitalize truncate text-slate-500">
                      {workspace.workspace_type}
                    </p>
                  </div>
                  {isSelected && <Check className="h-4 w-4 shrink-0 text-purple-400" />}
                </button>
              );
            })}
          </div>

          {/* Divider */}
          <div className="border-t border-white/5 my-1" />

          {/* Create Workspace Button */}
          <button
            onClick={() => {
              setDropdownOpen(false);
              setCreateDialogOpen(true);
            }}
            className="flex w-full items-center gap-3 px-4 py-2.5 text-left text-sm transition-colors hover:bg-white/5"
          >
            <div className="flex h-9 w-9 items-center justify-center rounded-xl border-2 border-dashed border-white/10">
              <Plus className="h-4 w-4 text-purple-400" />
            </div>
            <span className="font-medium text-purple-400">{t('workspace.create')}</span>
          </button>
        </div>
      )}

      {/* Create Workspace Dialog */}
      <CreateWorkspaceDialog
        open={createDialogOpen}
        onClose={() => setCreateDialogOpen(false)}
      />

      {/* Error Toast */}
      {showError && switchError && (
        <div className="fixed bottom-4 right-4 z-50 flex items-center gap-3 px-4 py-3 rounded-xl shadow-2xl bg-rose-500/10 border border-rose-500/20 backdrop-blur-xl animate-slide-up">
          <AlertCircle className="h-5 w-5 text-rose-500 shrink-0" />
          <div className="flex-1">
            <p className="text-sm font-medium text-rose-400">{t('workspace.switchFailed')}</p>
            <p className="text-xs text-rose-500/80 mt-0.5">{switchError}</p>
          </div>
          <button
            onClick={() => {
              setShowError(false);
              clearSwitchError();
            }}
            className="p-1 hover:bg-rose-500/10 rounded-lg transition-colors"
          >
            <X className="h-4 w-4 text-rose-500" />
          </button>
        </div>
      )}
    </div>
  );
}
