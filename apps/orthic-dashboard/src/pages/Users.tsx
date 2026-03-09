import { useState, useEffect } from 'react';
import { useTranslation } from 'react-i18next';
import { useQuery, useMutation, useQueryClient } from '@tanstack/react-query';
import { usersApi, UserItem, UserRole, InviteUserRequest } from '@/api/users';
import { Card, Button, StatusBadge, Modal, ModalFooter, Input } from '@/components/ui';
import {
  Search,
  RefreshCw,
  Plus,
  Edit3,
  ChevronLeft,
  ChevronRight,
  Users,
  AlertCircle,
  Mail,
  Shield,
  UserCheck,
  UserX,
} from 'lucide-react';
import { formatDateTime, formatRelativeTime, getInitials } from '@/lib/utils';
import toast from 'react-hot-toast';

// ==================== Constants ====================

const USER_ROLES: UserRole[] = ['admin', 'editor', 'viewer'];

const PAGE_SIZE_OPTIONS = [10, 20, 50];

// ==================== Helpers ====================

function getRoleColor(role: UserRole): string {
  switch (role) {
    case 'admin':
      return 'bg-purple-50 text-purple-700';
    case 'editor':
      return 'bg-blue-50 text-blue-700';
    case 'viewer':
      return 'bg-slate-100 text-slate-600';
  }
}

function getStatusBadgeVariant(status: string): 'active' | 'inactive' | 'pending' {
  switch (status) {
    case 'active':
      return 'active';
    case 'inactive':
      return 'inactive';
    case 'pending':
      return 'pending';
    default:
      return 'inactive';
  }
}

// ==================== Component ====================

export function UsersPage() {
  const { t } = useTranslation();
  const queryClient = useQueryClient();
  const [search, setSearch] = useState('');
  const [debouncedSearch, setDebouncedSearch] = useState('');
  const [page, setPage] = useState(1);
  const [pageSize, setPageSize] = useState(20);

  // Debounce search input (300ms)
  useEffect(() => {
    const timer = setTimeout(() => setDebouncedSearch(search), 300);
    return () => clearTimeout(timer);
  }, [search]);

  // Modal state
  const [inviteModalOpen, setInviteModalOpen] = useState(false);
  const [editRoleModalOpen, setEditRoleModalOpen] = useState(false);
  const [editingUser, setEditingUser] = useState<UserItem | null>(null);
  const [statusConfirmUser, setStatusConfirmUser] = useState<UserItem | null>(null);

  // Invite form state
  const [inviteEmail, setInviteEmail] = useState('');
  const [inviteRole, setInviteRole] = useState<UserRole>('viewer');

  // Edit role form state
  const [editRole, setEditRole] = useState<UserRole>('viewer');

  // Fetch users
  const { data, isLoading, refetch, isFetching, error } = useQuery({
    queryKey: ['users', page, pageSize, debouncedSearch],
    queryFn: () => usersApi.list({
      page,
      per_page: pageSize,
      search: debouncedSearch || undefined,
    }),
  });

  // Invite mutation
  const inviteMutation = useMutation({
    mutationFn: (req: InviteUserRequest) => usersApi.invite(req),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['users'] });
      closeInviteModal();
      toast.success(t('users.inviteSuccess'));
    },
    onError: () => {
      toast.error(t('users.inviteFailed'));
    },
  });

  // Update role mutation
  const updateRoleMutation = useMutation({
    mutationFn: ({ id, role }: { id: string; role: UserRole }) =>
      usersApi.updateRole(id, { role }),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['users'] });
      closeEditRoleModal();
      toast.success(t('users.roleUpdated'));
    },
    onError: () => {
      toast.error(t('users.roleUpdateFailed'));
    },
  });

  // Update status mutation
  const updateStatusMutation = useMutation({
    mutationFn: ({ id, status }: { id: string; status: 'active' | 'inactive' }) =>
      usersApi.updateStatus(id, { status }),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ['users'] });
      setStatusConfirmUser(null);
      toast.success(t('users.statusUpdated'));
    },
    onError: () => {
      toast.error(t('users.statusUpdateFailed'));
    },
  });

  // Modal handlers
  const openInviteModal = () => {
    setInviteEmail('');
    setInviteRole('viewer');
    setInviteModalOpen(true);
  };

  const closeInviteModal = () => {
    setInviteModalOpen(false);
  };

  const openEditRoleModal = (user: UserItem) => {
    setEditingUser(user);
    setEditRole(user.role as UserRole);
    setEditRoleModalOpen(true);
  };

  const closeEditRoleModal = () => {
    setEditRoleModalOpen(false);
    setEditingUser(null);
  };

  const handleInvite = () => {
    const email = inviteEmail.trim();
    if (!email) {
      toast.error(t('users.emailRequired'));
      return;
    }
    if (!/^[^\s@]+@[^\s@]+\.[^\s@]+$/.test(email)) {
      toast.error(t('users.invalidEmail'));
      return;
    }
    inviteMutation.mutate({ email, role: inviteRole });
  };

  const handleUpdateRole = () => {
    if (!editingUser) return;
    updateRoleMutation.mutate({ id: editingUser.id, role: editRole });
  };

  const handleToggleStatus = (user: UserItem) => {
    setStatusConfirmUser(user);
  };

  const confirmToggleStatus = () => {
    if (!statusConfirmUser) return;
    const newStatus = statusConfirmUser.status === 'active' ? 'inactive' : 'active';
    updateStatusMutation.mutate({ id: statusConfirmUser.id, status: newStatus });
  };

  const handleSearchChange = (e: React.ChangeEvent<HTMLInputElement>) => {
    setSearch(e.target.value);
    // Reset to page 1 when debounced search changes
  };

  useEffect(() => {
    setPage(1);
  }, [debouncedSearch]);

  const handlePageSizeChange = (e: React.ChangeEvent<HTMLSelectElement>) => {
    setPageSize(parseInt(e.target.value));
    setPage(1);
  };

  const totalPages = data ? Math.ceil(data.total / pageSize) : 0;

  return (
    <div className="space-y-6">
      {/* Header Actions */}
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div className="flex items-center gap-3">
          <div className="relative w-64">
            <Search className="absolute left-3 top-1/2 h-4 w-4 -translate-y-1/2 text-slate-400" />
            <input
              type="text"
              aria-label={t('common.search')}
              placeholder={t('users.search')}
              value={search}
              onChange={handleSearchChange}
              className="h-10 w-full rounded-lg border border-slate-200 bg-white pl-10 pr-4 text-sm text-slate-900 placeholder:text-slate-400 focus:border-indigo-500 focus:outline-none focus:ring-2 focus:ring-indigo-500/20"
            />
          </div>
        </div>
        <div className="flex items-center gap-2">
          <Button
            variant="secondary"
            onClick={() => refetch()}
            loading={isFetching}
            icon={<RefreshCw className="h-4 w-4" />}
          >
            {t('common.refresh')}
          </Button>
          <Button onClick={openInviteModal} icon={<Plus className="h-4 w-4" />}>
            {t('users.invite')}
          </Button>
        </div>
      </div>

      {error && (
        <div role="alert" className="flex items-center gap-3 rounded-lg border border-rose-200 bg-rose-50 p-4 text-sm text-rose-700">
          <AlertCircle className="h-5 w-5 flex-shrink-0" />
          <span>{t('users.loadFailed')}</span>
          <Button
            variant="secondary"
            size="sm"
            onClick={() => refetch()}
            className="ml-auto"
          >
            {t('common.tryAgain')}
          </Button>
        </div>
      )}

      {/* Users Table */}
      <Card padding="none">
        <div className="overflow-x-auto">
          <table className="w-full">
            <thead>
              <tr className="border-b border-slate-200 bg-slate-50">
                <th className="px-4 py-3 text-left text-xs font-medium uppercase text-slate-500">
                  {t('users.name')}
                </th>
                <th className="px-4 py-3 text-left text-xs font-medium uppercase text-slate-500">
                  {t('users.email')}
                </th>
                <th className="px-4 py-3 text-left text-xs font-medium uppercase text-slate-500">
                  {t('users.role')}
                </th>
                <th className="px-4 py-3 text-left text-xs font-medium uppercase text-slate-500">
                  {t('common.status')}
                </th>
                <th className="px-4 py-3 text-left text-xs font-medium uppercase text-slate-500">
                  {t('users.created')}
                </th>
                <th className="px-4 py-3 text-left text-xs font-medium uppercase text-slate-500">
                  {t('users.lastLogin')}
                </th>
                <th className="px-4 py-3 text-right text-xs font-medium uppercase text-slate-500">
                  {t('logs.actions')}
                </th>
              </tr>
            </thead>
            <tbody className="divide-y divide-slate-100">
              {isLoading ? (
                Array.from({ length: 5 }).map((_, i) => (
                  <tr key={i}>
                    <td className="px-4 py-3">
                      <div className="flex items-center gap-3">
                        <div className="h-8 w-8 animate-pulse rounded-full bg-slate-100" />
                        <div className="h-4 w-28 animate-pulse rounded bg-slate-100" />
                      </div>
                    </td>
                    <td className="px-4 py-3">
                      <div className="h-4 w-40 animate-pulse rounded bg-slate-100" />
                    </td>
                    <td className="px-4 py-3">
                      <div className="h-5 w-16 animate-pulse rounded-full bg-slate-100" />
                    </td>
                    <td className="px-4 py-3">
                      <div className="h-5 w-16 animate-pulse rounded-full bg-slate-100" />
                    </td>
                    <td className="px-4 py-3">
                      <div className="h-4 w-24 animate-pulse rounded bg-slate-100" />
                    </td>
                    <td className="px-4 py-3">
                      <div className="h-4 w-20 animate-pulse rounded bg-slate-100" />
                    </td>
                    <td className="px-4 py-3">
                      <div className="h-8 w-20 animate-pulse rounded bg-slate-100" />
                    </td>
                  </tr>
                ))
              ) : data?.data && data.data.length > 0 ? (
                data.data.map((user) => (
                  <tr key={user.id} className="hover:bg-slate-50 transition-colors">
                    <td className="px-4 py-3">
                      <div className="flex items-center gap-3">
                        <div className="flex h-8 w-8 items-center justify-center rounded-full bg-indigo-100 text-xs font-medium text-indigo-700">
                          {getInitials(user.name || user.email)}
                        </div>
                        <span className="text-sm font-medium text-slate-900">
                          {user.name || '--'}
                        </span>
                      </div>
                    </td>
                    <td className="px-4 py-3">
                      <div className="flex items-center gap-2">
                        <Mail className="h-3.5 w-3.5 text-slate-400" />
                        <span className="text-sm text-slate-600">{user.email}</span>
                      </div>
                    </td>
                    <td className="px-4 py-3">
                      <span
                        className={`inline-flex items-center gap-1 rounded-full px-2.5 py-0.5 text-xs font-medium ${getRoleColor(user.role as UserRole)}`}
                      >
                        <Shield className="h-3 w-3" />
                        {t(`users.role_${user.role}`)}
                      </span>
                    </td>
                    <td className="px-4 py-3">
                      <button
                        onClick={() => handleToggleStatus(user)}
                        className="cursor-pointer"
                        disabled={user.status === 'pending'}
                      >
                        <StatusBadge status={getStatusBadgeVariant(user.status)}>
                          {t(`users.status_${user.status}`)}
                        </StatusBadge>
                      </button>
                    </td>
                    <td className="px-4 py-3 text-sm text-slate-500">
                      <span title={formatDateTime(user.created_at)}>
                        {formatRelativeTime(user.created_at)}
                      </span>
                    </td>
                    <td className="px-4 py-3 text-sm text-slate-500">
                      {user.last_login_at ? (
                        <span title={formatDateTime(user.last_login_at)}>
                          {formatRelativeTime(user.last_login_at)}
                        </span>
                      ) : (
                        <span className="text-slate-400">--</span>
                      )}
                    </td>
                    <td className="px-4 py-3">
                      <div className="flex items-center justify-end gap-1">
                        <button
                          onClick={() => openEditRoleModal(user)}
                          className="rounded-lg p-2 text-slate-400 hover:bg-slate-100 hover:text-slate-600 transition-colors"
                          title={t('users.editRole')}
                        >
                          <Edit3 className="h-4 w-4" />
                        </button>
                        {user.status === 'active' ? (
                          <button
                            onClick={() => handleToggleStatus(user)}
                            className="rounded-lg p-2 text-slate-400 hover:bg-rose-50 hover:text-rose-600 transition-colors"
                            title={t('users.disable')}
                          >
                            <UserX className="h-4 w-4" />
                          </button>
                        ) : user.status === 'inactive' ? (
                          <button
                            onClick={() => handleToggleStatus(user)}
                            className="rounded-lg p-2 text-slate-400 hover:bg-emerald-50 hover:text-emerald-600 transition-colors"
                            title={t('users.enable')}
                          >
                            <UserCheck className="h-4 w-4" />
                          </button>
                        ) : null}
                      </div>
                    </td>
                  </tr>
                ))
              ) : (
                <tr>
                  <td colSpan={7} className="px-6 py-12 text-center">
                    <div className="text-slate-500">
                      <Users className="mx-auto h-12 w-12 text-slate-300" />
                      <p className="mt-4 text-lg font-medium text-slate-900">
                        {t('users.noUsers')}
                      </p>
                      <p className="mt-1 text-sm text-slate-500">
                        {t('users.noUsersDesc')}
                      </p>
                      <Button
                        onClick={openInviteModal}
                        className="mt-4"
                        icon={<Plus className="h-4 w-4" />}
                      >
                        {t('users.invite')}
                      </Button>
                    </div>
                  </td>
                </tr>
              )}
            </tbody>
          </table>
        </div>

        {/* Pagination */}
        {data && data.total > 0 && (
          <div className="flex items-center justify-between border-t border-slate-200 px-6 py-3">
            <div className="flex items-center gap-4">
              <p className="text-sm text-slate-500">
                {t('logs.page')} {page} {t('logs.of')} {totalPages} ({data.total}{' '}
                {t('common.total')})
              </p>
              <select
                value={pageSize}
                onChange={handlePageSizeChange}
                className="h-8 rounded-lg border border-slate-200 bg-white px-2 text-sm text-slate-700 focus:border-indigo-500 focus:outline-none focus:ring-2 focus:ring-indigo-500/20"
              >
                {PAGE_SIZE_OPTIONS.map((size) => (
                  <option key={size} value={size}>
                    {size} / {t('logs.page').toLowerCase()}
                  </option>
                ))}
              </select>
            </div>
            <div className="flex items-center gap-2">
              <Button
                variant="secondary"
                size="sm"
                disabled={page === 1}
                onClick={() => setPage(page - 1)}
                icon={<ChevronLeft className="h-4 w-4" />}
              >
                {t('logs.previousPage')}
              </Button>
              <Button
                variant="secondary"
                size="sm"
                disabled={page >= totalPages}
                onClick={() => setPage(page + 1)}
              >
                {t('logs.nextPage')}
                <ChevronRight className="ml-1 h-4 w-4" />
              </Button>
            </div>
          </div>
        )}
      </Card>

      {/* Invite User Modal */}
      <Modal
        isOpen={inviteModalOpen}
        onClose={closeInviteModal}
        title={t('users.inviteUser')}
        size="sm"
      >
        <div className="space-y-4">
          <Input
            label={t('users.email')}
            type="email"
            placeholder={t('users.emailPlaceholder')}
            value={inviteEmail}
            onChange={(e) => setInviteEmail(e.target.value)}
            required
          />

          <div>
            <label className="mb-2 block text-sm font-medium text-slate-700">
              {t('users.role')} *
            </label>
            <div className="space-y-2">
              {USER_ROLES.map((role) => (
                <button
                  key={role}
                  onClick={() => setInviteRole(role)}
                  className={`flex w-full items-center gap-3 rounded-lg border px-4 py-3 text-left text-sm transition-colors ${
                    inviteRole === role
                      ? 'border-indigo-500 bg-indigo-50 text-indigo-700'
                      : 'border-slate-200 text-slate-600 hover:border-slate-300'
                  }`}
                >
                  <Shield className={`h-4 w-4 ${inviteRole === role ? 'text-indigo-600' : 'text-slate-400'}`} />
                  <div>
                    <div className="font-medium">{t(`users.role_${role}`)}</div>
                    <div className="text-xs text-slate-500">{t(`users.roleDesc_${role}`)}</div>
                  </div>
                </button>
              ))}
            </div>
          </div>

          <ModalFooter>
            <Button variant="secondary" onClick={closeInviteModal}>
              {t('common.cancel')}
            </Button>
            <Button
              onClick={handleInvite}
              loading={inviteMutation.isPending}
              icon={<Mail className="h-4 w-4" />}
            >
              {t('users.sendInvite')}
            </Button>
          </ModalFooter>
        </div>
      </Modal>

      {/* Edit Role Modal */}
      <Modal
        isOpen={editRoleModalOpen}
        onClose={closeEditRoleModal}
        title={t('users.editRole')}
        size="sm"
      >
        <div className="space-y-4">
          {editingUser && (
            <div className="flex items-center gap-3 rounded-lg border border-slate-200 bg-slate-50 p-3">
              <div className="flex h-10 w-10 items-center justify-center rounded-full bg-indigo-100 text-sm font-medium text-indigo-700">
                {getInitials(editingUser.name || editingUser.email)}
              </div>
              <div>
                <div className="text-sm font-medium text-slate-900">
                  {editingUser.name || editingUser.email}
                </div>
                <div className="text-xs text-slate-500">{editingUser.email}</div>
              </div>
            </div>
          )}

          <div>
            <label className="mb-2 block text-sm font-medium text-slate-700">
              {t('users.role')}
            </label>
            <div className="space-y-2">
              {USER_ROLES.map((role) => (
                <button
                  key={role}
                  onClick={() => setEditRole(role)}
                  className={`flex w-full items-center gap-3 rounded-lg border px-4 py-3 text-left text-sm transition-colors ${
                    editRole === role
                      ? 'border-indigo-500 bg-indigo-50 text-indigo-700'
                      : 'border-slate-200 text-slate-600 hover:border-slate-300'
                  }`}
                >
                  <Shield className={`h-4 w-4 ${editRole === role ? 'text-indigo-600' : 'text-slate-400'}`} />
                  <div>
                    <div className="font-medium">{t(`users.role_${role}`)}</div>
                    <div className="text-xs text-slate-500">{t(`users.roleDesc_${role}`)}</div>
                  </div>
                </button>
              ))}
            </div>
          </div>

          <ModalFooter>
            <Button variant="secondary" onClick={closeEditRoleModal}>
              {t('common.cancel')}
            </Button>
            <Button
              onClick={handleUpdateRole}
              loading={updateRoleMutation.isPending}
              disabled={editingUser?.role === editRole}
            >
              {t('common.save')}
            </Button>
          </ModalFooter>
        </div>
      </Modal>

      {/* Enable/Disable Confirmation Modal */}
      <Modal
        isOpen={!!statusConfirmUser}
        onClose={() => setStatusConfirmUser(null)}
        title={
          statusConfirmUser?.status === 'active'
            ? t('users.disableUser')
            : t('users.enableUser')
        }
        size="sm"
      >
        <div className="space-y-4">
          <div className="flex items-start gap-3">
            <AlertCircle
              className={`h-5 w-5 mt-0.5 ${
                statusConfirmUser?.status === 'active' ? 'text-rose-500' : 'text-emerald-500'
              }`}
            />
            <p className="text-sm text-slate-600">
              {statusConfirmUser?.status === 'active'
                ? t('users.disableConfirm', { name: statusConfirmUser?.name || statusConfirmUser?.email })
                : t('users.enableConfirm', { name: statusConfirmUser?.name || statusConfirmUser?.email })}
            </p>
          </div>
          <ModalFooter>
            <Button variant="secondary" onClick={() => setStatusConfirmUser(null)}>
              {t('common.cancel')}
            </Button>
            <Button
              variant={statusConfirmUser?.status === 'active' ? 'danger' : 'primary'}
              onClick={confirmToggleStatus}
              loading={updateStatusMutation.isPending}
            >
              {statusConfirmUser?.status === 'active'
                ? t('users.disable')
                : t('users.enable')}
            </Button>
          </ModalFooter>
        </div>
      </Modal>
    </div>
  );
}

export default UsersPage;
