import { useState } from 'react';
import { useNavigate, Link } from 'react-router-dom';
import { useTranslation, Trans } from 'react-i18next';
import { authApi } from '@/api/auth';
import { Button, Input, Card } from '@/components/ui';
import { Eye, EyeOff, AlertCircle, Check } from 'lucide-react';
import toast from 'react-hot-toast';

export function RegisterPage() {
  const navigate = useNavigate();
  const { t } = useTranslation();

  const [email, setEmail] = useState('');
  const [displayName, setDisplayName] = useState('');
  const [password, setPassword] = useState('');
  const [confirmPassword, setConfirmPassword] = useState('');
  const [showPassword, setShowPassword] = useState(false);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState('');
  const [success, setSuccess] = useState(false);

  // Password strength indicators
  const passwordChecks = {
    minLength: password.length >= 8,
    hasUppercase: /[A-Z]/.test(password),
    hasLowercase: /[a-z]/.test(password),
    hasNumber: /\d/.test(password),
  };

  const isPasswordStrong = Object.values(passwordChecks).every(Boolean);

  const handleRegister = async (e: React.FormEvent) => {
    e.preventDefault();
    setError('');

    // Validation
    if (password !== confirmPassword) {
      setError(t('auth.passwordsDoNotMatch'));
      return;
    }

    if (!isPasswordStrong) {
      setError(t('auth.createStrongerPassword'));
      return;
    }

    setLoading(true);

    try {
      await authApi.register({
        email,
        password,
        display_name: displayName || undefined,
      });

      setSuccess(true);
      toast.success(t('auth.accountCreated'));
    } catch (err: unknown) {
      const message = err instanceof Error ? err.message : t('auth.registrationFailed');
      setError(message);
    } finally {
      setLoading(false);
    }
  };

  if (success) {
    return (
      <div className="flex min-h-screen items-center justify-center bg-gray-50 px-4 py-12 dark:bg-gray-900">
        <div className="w-full max-w-md">
          <Card>
            <div className="text-center">
              <div className="mx-auto mb-4 flex h-12 w-12 items-center justify-center rounded-full bg-success-100 dark:bg-success-900/20">
                <Check className="h-6 w-6 text-success-600" />
              </div>
              <h2 className="text-xl font-semibold text-gray-900 dark:text-white">
                {t('auth.checkYourEmail')}
              </h2>
              <p className="mt-2 text-gray-500 dark:text-gray-400">
                <Trans i18nKey="auth.verificationSent" values={{ email }} />
              </p>
              <Button
                className="mt-6 w-full"
                variant="secondary"
                onClick={() => navigate('/login')}
              >
                {t('auth.backToLogin')}
              </Button>
            </div>
          </Card>
        </div>
      </div>
    );
  }

  return (
    <div className="flex min-h-screen items-center justify-center bg-gray-50 px-4 py-12 dark:bg-gray-900">
      <div className="w-full max-w-md">
        {/* Logo */}
        <div className="mb-8 text-center">
          <div className="mx-auto mb-4 flex h-12 w-12 items-center justify-center rounded-xl bg-primary-600">
            <span className="text-2xl font-bold text-white">O</span>
          </div>
          <h1 className="text-2xl font-bold text-gray-900 dark:text-white">{t('auth.createYourAccount')}</h1>
          <p className="mt-2 text-gray-500 dark:text-gray-400">
            {t('auth.getStarted')}
          </p>
        </div>

        <Card>
          {/* Error Message */}
          {error && (
            <div className="mb-4 flex items-center gap-2 rounded-lg bg-error-50 p-3 text-sm text-error-600 dark:bg-error-500/10 dark:text-error-400">
              <AlertCircle className="h-4 w-4 flex-shrink-0" />
              {error}
            </div>
          )}

          <form onSubmit={handleRegister} className="space-y-4">
            <Input
              label={t('auth.email')}
              type="email"
              placeholder={t('auth.emailPlaceholder')}
              value={email}
              onChange={(e) => setEmail(e.target.value)}
              required
              autoComplete="email"
            />

            <Input
              label={t('auth.displayName')}
              type="text"
              placeholder={t('auth.displayNamePlaceholder')}
              value={displayName}
              onChange={(e) => setDisplayName(e.target.value)}
              autoComplete="name"
            />

            <div>
              <Input
                label={t('auth.password')}
                type={showPassword ? 'text' : 'password'}
                placeholder={t('auth.createPassword')}
                value={password}
                onChange={(e) => setPassword(e.target.value)}
                required
                autoComplete="new-password"
                rightIcon={
                  <button
                    type="button"
                    onClick={() => setShowPassword(!showPassword)}
                    className="text-gray-400 hover:text-gray-600"
                  >
                    {showPassword ? <EyeOff className="h-4 w-4" /> : <Eye className="h-4 w-4" />}
                  </button>
                }
              />
              {/* Password Strength */}
              {password && (
                <div className="mt-2 space-y-1">
                  <PasswordCheck passed={passwordChecks.minLength} label={t('auth.passwordMinLength')} />
                  <PasswordCheck passed={passwordChecks.hasUppercase} label={t('auth.passwordUppercase')} />
                  <PasswordCheck passed={passwordChecks.hasLowercase} label={t('auth.passwordLowercase')} />
                  <PasswordCheck passed={passwordChecks.hasNumber} label={t('auth.passwordNumber')} />
                </div>
              )}
            </div>

            <Input
              label={t('auth.confirmPassword')}
              type={showPassword ? 'text' : 'password'}
              placeholder={t('auth.confirmYourPassword')}
              value={confirmPassword}
              onChange={(e) => setConfirmPassword(e.target.value)}
              required
              autoComplete="new-password"
              error={
                confirmPassword && password !== confirmPassword
                  ? t('auth.passwordsDoNotMatch')
                  : undefined
              }
            />

            <div className="pt-2">
              <label className="flex items-start gap-2">
                <input
                  type="checkbox"
                  required
                  className="mt-1 h-4 w-4 rounded border-gray-300 text-primary-600 focus:ring-primary-500"
                />
                <span className="text-sm text-gray-600 dark:text-gray-400">
                  {t('auth.agreeToTerms')}{' '}
                  <a href="#" className="text-primary-600 hover:text-primary-700 dark:text-primary-400">
                    {t('auth.termsOfService')}
                  </a>{' '}
                  {t('auth.and')}{' '}
                  <a href="#" className="text-primary-600 hover:text-primary-700 dark:text-primary-400">
                    {t('auth.privacyPolicy')}
                  </a>
                </span>
              </label>
            </div>

            <Button type="submit" className="w-full" loading={loading}>
              {t('auth.createAccount')}
            </Button>
          </form>

          {/* Login Link */}
          <p className="mt-6 text-center text-sm text-gray-500 dark:text-gray-400">
            {t('auth.alreadyHaveAccount')}{' '}
            <Link
              to="/login"
              className="font-medium text-primary-600 hover:text-primary-700 dark:text-primary-400"
            >
              {t('auth.signIn')}
            </Link>
          </p>
        </Card>
      </div>
    </div>
  );
}

// Password check component
function PasswordCheck({ passed, label }: { passed: boolean; label: string }) {
  return (
    <div className="flex items-center gap-2 text-xs">
      <div
        className={`h-1.5 w-1.5 rounded-full ${
          passed ? 'bg-success-500' : 'bg-gray-300 dark:bg-gray-600'
        }`}
      />
      <span className={passed ? 'text-success-600' : 'text-gray-500 dark:text-gray-400'}>
        {label}
      </span>
    </div>
  );
}
