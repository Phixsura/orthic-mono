import { useState, useEffect } from 'react';
import { useTranslation } from 'react-i18next';
import { useMutation } from '@tanstack/react-query';
import { useAuthStore } from '@/stores/auth';
import { authApi } from '@/api/auth';
import { Card, CardHeader, Button, Input, Modal, ModalFooter } from '@/components/ui';
import { User, Shield, Building2, AlertCircle } from 'lucide-react';
import toast from 'react-hot-toast';

type SettingsTab = 'profile' | 'security' | 'organization';

// TODO: Add unsaved changes detection (e.g., beforeunload warning, dirty-form tracking)
// to prevent users from accidentally navigating away with unsaved profile changes.
export function SettingsPage() {
  const { t } = useTranslation();
  const { user, currentOrganization } = useAuthStore();
  const [activeTab, setActiveTab] = useState<SettingsTab>('profile');

  // Profile form state - reset when user data changes (e.g., navigating away and back)
  const [displayName, setDisplayName] = useState(user?.display_name || '');
  const [email] = useState(user?.email || '');

  useEffect(() => {
    setDisplayName(user?.display_name || '');
  }, [user?.display_name]);

  // Password form state
  const [passwordModalOpen, setPasswordModalOpen] = useState(false);
  const [currentPassword, setCurrentPassword] = useState('');
  const [newPassword, setNewPassword] = useState('');
  const [confirmPassword, setConfirmPassword] = useState('');

  // Update profile mutation
  const updateProfileMutation = useMutation({
    mutationFn: (data: { display_name: string }) => authApi.updateMe(data),
    onSuccess: (updatedUser) => {
      useAuthStore.getState().setUser(updatedUser);
      toast.success(t('settings.profileUpdated'));
    },
    onError: () => {
      toast.error(t('settings.profileUpdateFailed'));
    },
  });

  // Change password mutation
  const changePasswordMutation = useMutation({
    mutationFn: (data: { currentPassword: string; newPassword: string }) =>
      authApi.changePassword(data.currentPassword, data.newPassword),
    onSuccess: () => {
      setPasswordModalOpen(false);
      setCurrentPassword('');
      setNewPassword('');
      setConfirmPassword('');
      toast.success(t('settings.passwordChanged'));
    },
    onError: () => {
      toast.error(t('settings.passwordChangeFailed'));
    },
  });

  const handlePasswordChange = () => {
    if (newPassword !== confirmPassword) {
      toast.error(t('settings.passwordsDoNotMatch'));
      return;
    }
    if (newPassword.length < 8) {
      toast.error(t('settings.minPasswordLength'));
      return;
    }
    changePasswordMutation.mutate({
      currentPassword,
      newPassword,
    });
  };

  const tabs = [
    { id: 'profile' as const, labelKey: 'settings.profile', icon: User },
    { id: 'security' as const, labelKey: 'settings.security', icon: Shield },
    { id: 'organization' as const, labelKey: 'settings.organization', icon: Building2 },
  ];

  return (
    <div className="mx-auto max-w-4xl">
      {/* Tabs */}
      <div role="tablist" className="mb-6 flex border-b border-slate-200">
        {tabs.map((tab) => (
          <button
            key={tab.id}
            role="tab"
            aria-selected={activeTab === tab.id}
            onClick={() => setActiveTab(tab.id)}
            className={`flex items-center gap-2 px-4 py-3 text-sm font-medium border-b-2 transition-colors ${
              activeTab === tab.id
                ? 'border-indigo-500 text-indigo-600'
                : 'border-transparent text-slate-500 hover:text-slate-700 hover:border-slate-300'
            }`}
          >
            <tab.icon className="h-4 w-4" />
            {t(tab.labelKey)}
          </button>
        ))}
      </div>

      {/* Profile Tab */}
      {activeTab === 'profile' && (
        <Card role="tabpanel">
          <CardHeader title={t('settings.profileSettings')} />
          <div className="mt-6 space-y-4">
            <Input
              label={t('settings.displayName')}
              value={displayName}
              onChange={(e) => setDisplayName(e.target.value)}
              placeholder={t('settings.displayNamePlaceholder')}
            />
            <Input
              label={t('settings.emailAddress')}
              value={email}
              disabled
              hint={t('settings.emailCannotChange')}
            />
            <div className="flex justify-end pt-4">
              <Button
                onClick={() => updateProfileMutation.mutate({ display_name: displayName })}
                loading={updateProfileMutation.isPending}
                disabled={displayName === (user?.display_name || '')}
              >
                {t('common.save')}
              </Button>
            </div>
          </div>
        </Card>
      )}

      {/* Security Tab */}
      {activeTab === 'security' && (
        <div role="tabpanel" className="space-y-6">
          <Card>
            <CardHeader title={t('settings.password')} description={t('settings.changeYourPassword')} />
            <div className="mt-6">
              <Button variant="secondary" onClick={() => setPasswordModalOpen(true)}>
                {t('settings.changePassword')}
              </Button>
            </div>
          </Card>

          <Card>
            <CardHeader
              title={t('settings.twoFactorAuth')}
              description={t('settings.addExtraSecurity')}
            />
            <div className="mt-6">
              <div className="p-4 bg-slate-50 rounded-lg text-slate-500 text-sm">
                Multi-factor authentication will be available in a future release.
              </div>
            </div>
          </Card>

          <Card>
            <CardHeader title={t('settings.activeSessions')} description={t('settings.manageActiveSessions')} />
            <div className="mt-6">
              <p className="text-sm text-slate-500">{t('settings.sessionManagementComingSoon')}</p>
            </div>
          </Card>
        </div>
      )}

      {/* Organization Tab */}
      {activeTab === 'organization' && (
        <Card role="tabpanel">
          <CardHeader
            title={t('settings.organizationSettings')}
          />
          <div className="mt-6 space-y-4">
            {currentOrganization ? (
              <>
                <Input
                  label={t('settings.organizationName')}
                  value={currentOrganization.name}
                  disabled
                />
                <Input
                  label={t('settings.organizationId')}
                  value={currentOrganization.id}
                  disabled
                />
                <div className="rounded-lg bg-amber-50 border border-amber-200 p-4">
                  <div className="flex items-start gap-3">
                    <AlertCircle className="h-5 w-5 text-amber-600" />
                    <div>
                      <p className="text-sm font-medium text-amber-800">
                        {t('settings.orgManagedByAdmins')}
                      </p>
                      <p className="mt-1 text-sm text-amber-700">
                        {t('settings.contactOrgAdmin')}
                      </p>
                    </div>
                  </div>
                </div>
              </>
            ) : (
              <p className="text-sm text-slate-500">{t('settings.notPartOfOrg')}</p>
            )}
          </div>
        </Card>
      )}

      {/* Change Password Modal */}
      <Modal
        isOpen={passwordModalOpen}
        onClose={() => setPasswordModalOpen(false)}
        title={t('settings.changePassword')}
        size="sm"
      >
        <div className="space-y-4">
          <Input
            label={t('settings.currentPassword')}
            type="password"
            value={currentPassword}
            onChange={(e) => setCurrentPassword(e.target.value)}
            required
          />
          <Input
            label={t('settings.newPassword')}
            type="password"
            value={newPassword}
            onChange={(e) => setNewPassword(e.target.value)}
            required
            hint={t('settings.minPasswordLength')}
          />
          <Input
            label={t('settings.confirmNewPassword')}
            type="password"
            value={confirmPassword}
            onChange={(e) => setConfirmPassword(e.target.value)}
            required
            error={confirmPassword && newPassword !== confirmPassword ? t('settings.passwordsDoNotMatch') : undefined}
          />
          <ModalFooter>
            <Button variant="secondary" onClick={() => setPasswordModalOpen(false)}>
              {t('common.cancel')}
            </Button>
            <Button onClick={handlePasswordChange} loading={changePasswordMutation.isPending}>
              {t('settings.changePassword')}
            </Button>
          </ModalFooter>
        </div>
      </Modal>

    </div>
  );
}
