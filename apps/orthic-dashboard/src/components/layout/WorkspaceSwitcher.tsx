import { useState } from 'react';
import { useQueryClient } from '@tanstack/react-query';
import { cn } from '@/lib/utils';
import { useAuthStore } from '@/stores/auth';
import { useTheme } from '@/contexts/ThemeContext';
import { ChevronDown, Briefcase, User, Users, FolderKanban, Check, Loader2, Plus } from 'lucide-react';
import { Workspace } from '@/api/auth';
import { CreateWorkspaceDialog } from './CreateWorkspaceDialog';

const workspaceTypeIcon = {
  personal: User,
  team: Users,
  project: FolderKanban,
};

export function WorkspaceSwitcher() {
  const { theme } = useTheme();
  const queryClient = useQueryClient();
  const { workspaces, currentWorkspace, switchWorkspace } = useAuthStore();
  const [dropdownOpen, setDropdownOpen] = useState(false);
  const [switching, setSwitching] = useState(false);
  const [createDialogOpen, setCreateDialogOpen] = useState(false);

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
      // Invalidate all queries to refetch data for the new workspace
      queryClient.invalidateQueries();
    }
  };

  if (workspaces.length === 0) {
    return null;
  }

  const Icon = currentWorkspace
    ? workspaceTypeIcon[currentWorkspace.workspace_type]
    : Briefcase;

  return (
    <div className="px-3 py-2">
      <button
        onClick={() => setDropdownOpen(!dropdownOpen)}
        disabled={switching}
        className={cn(
          'flex w-full items-center justify-between rounded-xl px-3 py-2.5 text-left transition-all',
          theme.sidebar_item_hover,
          switching && 'opacity-50 cursor-not-allowed'
        )}
      >
        <div className="flex items-center gap-3">
          <div
            className={cn(
              'flex h-8 w-8 items-center justify-center rounded-lg',
              theme.tag_bg
            )}
          >
            {switching ? (
              <Loader2 className={cn('h-4 w-4 animate-spin', theme.accent_color)} />
            ) : (
              <Icon className={cn('h-4 w-4', theme.accent_color)} />
            )}
          </div>
          <div className="min-w-0">
            <p className={cn('truncate text-sm font-medium', theme.text_primary)}>
              {currentWorkspace?.name || 'Select Workspace'}
            </p>
            <p className={cn('truncate text-xs capitalize', theme.text_tertiary)}>
              {currentWorkspace?.workspace_type || 'workspace'}
            </p>
          </div>
        </div>
        <ChevronDown
          className={cn(
            'h-4 w-4 transition-transform',
            theme.text_tertiary,
            dropdownOpen && 'rotate-180'
          )}
        />
      </button>

      {dropdownOpen && (
        <div
          className={cn(
            'mt-2 rounded-xl py-1 shadow-lg',
            theme.card_bg,
            theme.border_base,
            'border'
          )}
        >
          {workspaces.map((workspace) => {
            const WsIcon = workspaceTypeIcon[workspace.workspace_type] || Briefcase;
            const isSelected = currentWorkspace?.id === workspace.id;

            return (
              <button
                key={workspace.id}
                onClick={() => handleSwitch(workspace)}
                disabled={switching}
                className={cn(
                  'flex w-full items-center gap-3 px-3 py-2 text-left text-sm',
                  theme.sidebar_item_hover,
                  isSelected && theme.sidebar_item_active
                )}
              >
                <WsIcon className={cn('h-4 w-4', theme.text_tertiary)} />
                <span className={cn('flex-1', theme.text_secondary)}>
                  {workspace.name}
                </span>
                {isSelected && (
                  <Check className={cn('h-4 w-4', theme.accent_color)} />
                )}
              </button>
            );
          })}

          {/* Divider */}
          <div className={cn('my-1 border-t', theme.border_base)} />

          {/* Create Workspace Button */}
          <button
            onClick={() => {
              setDropdownOpen(false);
              setCreateDialogOpen(true);
            }}
            className={cn(
              'flex w-full items-center gap-3 px-3 py-2 text-left text-sm',
              theme.sidebar_item_hover
            )}
          >
            <Plus className={cn('h-4 w-4', theme.accent_color)} />
            <span className={cn('flex-1', theme.accent_color)}>
              Create Workspace
            </span>
          </button>
        </div>
      )}

      {/* Create Workspace Dialog */}
      <CreateWorkspaceDialog
        open={createDialogOpen}
        onClose={() => setCreateDialogOpen(false)}
      />
    </div>
  );
}
