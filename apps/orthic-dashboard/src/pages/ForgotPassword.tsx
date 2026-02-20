import { useState } from 'react';
import { Link, useNavigate, useSearchParams } from 'react-router-dom';
import { authApi } from '@/api/auth';
import { Button, Input, Card } from '@/components/ui';
import { AlertCircle, Check, ArrowLeft, Eye, EyeOff } from 'lucide-react';
import toast from 'react-hot-toast';

export function ForgotPasswordPage() {
  const navigate = useNavigate();
  const [searchParams] = useSearchParams();
  const resetToken = searchParams.get('token');

  // Request reset state
  const [email, setEmail] = useState('');
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState('');
  const [emailSent, setEmailSent] = useState(false);

  // Reset password state (when token is present)
  const [newPassword, setNewPassword] = useState('');
  const [confirmPassword, setConfirmPassword] = useState('');
  const [showPassword, setShowPassword] = useState(false);
  const [resetSuccess, setResetSuccess] = useState(false);

  // Password strength
  const passwordChecks = {
    minLength: newPassword.length >= 8,
    hasUppercase: /[A-Z]/.test(newPassword),
    hasLowercase: /[a-z]/.test(newPassword),
    hasNumber: /\d/.test(newPassword),
  };
  const isPasswordStrong = Object.values(passwordChecks).every(Boolean);

  const handleRequestReset = async (e: React.FormEvent) => {
    e.preventDefault();
    setError('');
    setLoading(true);

    try {
      await authApi.resetPassword({ email });
      setEmailSent(true);
      toast.success('Reset instructions sent!');
    } catch {
      setError('Failed to send reset email. Please check your email address.');
    } finally {
      setLoading(false);
    }
  };

  const handleResetPassword = async (e: React.FormEvent) => {
    e.preventDefault();
    setError('');

    if (newPassword !== confirmPassword) {
      setError('Passwords do not match');
      return;
    }

    if (!isPasswordStrong) {
      setError('Please create a stronger password');
      return;
    }

    setLoading(true);

    try {
      await authApi.confirmResetPassword({
        token: resetToken!,
        new_password: newPassword,
      });
      setResetSuccess(true);
      toast.success('Password reset successfully!');
    } catch {
      setError('Failed to reset password. The link may have expired.');
    } finally {
      setLoading(false);
    }
  };

  // Success state after password reset
  if (resetSuccess) {
    return (
      <div className="flex min-h-screen items-center justify-center bg-gray-50 px-4 py-12 dark:bg-gray-900">
        <div className="w-full max-w-md">
          <Card>
            <div className="text-center">
              <div className="mx-auto mb-4 flex h-12 w-12 items-center justify-center rounded-full bg-success-100 dark:bg-success-900/20">
                <Check className="h-6 w-6 text-success-600" />
              </div>
              <h2 className="text-xl font-semibold text-gray-900 dark:text-white">
                Password Reset Complete
              </h2>
              <p className="mt-2 text-gray-500 dark:text-gray-400">
                Your password has been successfully reset. You can now sign in with your new password.
              </p>
              <Button className="mt-6 w-full" onClick={() => navigate('/login')}>
                Sign In
              </Button>
            </div>
          </Card>
        </div>
      </div>
    );
  }

  // Reset password form (when token is present)
  if (resetToken) {
    return (
      <div className="flex min-h-screen items-center justify-center bg-gray-50 px-4 py-12 dark:bg-gray-900">
        <div className="w-full max-w-md">
          <div className="mb-8 text-center">
            <div className="mx-auto mb-4 flex h-12 w-12 items-center justify-center rounded-xl bg-primary-600">
              <span className="text-2xl font-bold text-white">O</span>
            </div>
            <h1 className="text-2xl font-bold text-gray-900 dark:text-white">Set new password</h1>
            <p className="mt-2 text-gray-500 dark:text-gray-400">
              Create a strong password for your account
            </p>
          </div>

          <Card>
            {error && (
              <div className="mb-4 flex items-center gap-2 rounded-lg bg-error-50 p-3 text-sm text-error-600 dark:bg-error-500/10 dark:text-error-400">
                <AlertCircle className="h-4 w-4 flex-shrink-0" />
                {error}
              </div>
            )}

            <form onSubmit={handleResetPassword} className="space-y-4">
              <div>
                <Input
                  label="New Password"
                  type={showPassword ? 'text' : 'password'}
                  placeholder="Enter new password"
                  value={newPassword}
                  onChange={(e) => setNewPassword(e.target.value)}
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
                {newPassword && (
                  <div className="mt-2 space-y-1">
                    <PasswordCheck passed={passwordChecks.minLength} label="At least 8 characters" />
                    <PasswordCheck passed={passwordChecks.hasUppercase} label="One uppercase letter" />
                    <PasswordCheck passed={passwordChecks.hasLowercase} label="One lowercase letter" />
                    <PasswordCheck passed={passwordChecks.hasNumber} label="One number" />
                  </div>
                )}
              </div>

              <Input
                label="Confirm Password"
                type={showPassword ? 'text' : 'password'}
                placeholder="Confirm new password"
                value={confirmPassword}
                onChange={(e) => setConfirmPassword(e.target.value)}
                required
                autoComplete="new-password"
                error={
                  confirmPassword && newPassword !== confirmPassword
                    ? 'Passwords do not match'
                    : undefined
                }
              />

              <Button type="submit" className="w-full" loading={loading}>
                Reset Password
              </Button>
            </form>
          </Card>
        </div>
      </div>
    );
  }

  // Email sent success
  if (emailSent) {
    return (
      <div className="flex min-h-screen items-center justify-center bg-gray-50 px-4 py-12 dark:bg-gray-900">
        <div className="w-full max-w-md">
          <Card>
            <div className="text-center">
              <div className="mx-auto mb-4 flex h-12 w-12 items-center justify-center rounded-full bg-success-100 dark:bg-success-900/20">
                <Check className="h-6 w-6 text-success-600" />
              </div>
              <h2 className="text-xl font-semibold text-gray-900 dark:text-white">
                Check your email
              </h2>
              <p className="mt-2 text-gray-500 dark:text-gray-400">
                We've sent password reset instructions to <strong>{email}</strong>.
                Please check your inbox.
              </p>
              <p className="mt-4 text-sm text-gray-400">
                Didn't receive the email? Check your spam folder or{' '}
                <button
                  onClick={() => setEmailSent(false)}
                  className="text-primary-600 hover:text-primary-700 dark:text-primary-400"
                >
                  try again
                </button>
              </p>
              <Button
                className="mt-6 w-full"
                variant="secondary"
                onClick={() => navigate('/login')}
              >
                Back to Login
              </Button>
            </div>
          </Card>
        </div>
      </div>
    );
  }

  // Request reset form
  return (
    <div className="flex min-h-screen items-center justify-center bg-gray-50 px-4 py-12 dark:bg-gray-900">
      <div className="w-full max-w-md">
        <div className="mb-8 text-center">
          <div className="mx-auto mb-4 flex h-12 w-12 items-center justify-center rounded-xl bg-primary-600">
            <span className="text-2xl font-bold text-white">O</span>
          </div>
          <h1 className="text-2xl font-bold text-gray-900 dark:text-white">Reset your password</h1>
          <p className="mt-2 text-gray-500 dark:text-gray-400">
            Enter your email and we'll send you reset instructions
          </p>
        </div>

        <Card>
          {error && (
            <div className="mb-4 flex items-center gap-2 rounded-lg bg-error-50 p-3 text-sm text-error-600 dark:bg-error-500/10 dark:text-error-400">
              <AlertCircle className="h-4 w-4 flex-shrink-0" />
              {error}
            </div>
          )}

          <form onSubmit={handleRequestReset} className="space-y-4">
            <Input
              label="Email"
              type="email"
              placeholder="you@example.com"
              value={email}
              onChange={(e) => setEmail(e.target.value)}
              required
              autoComplete="email"
            />

            <Button type="submit" className="w-full" loading={loading}>
              Send Reset Instructions
            </Button>
          </form>

          <Link
            to="/login"
            className="mt-6 flex items-center justify-center gap-2 text-sm text-gray-500 hover:text-gray-700 dark:text-gray-400 dark:hover:text-gray-300"
          >
            <ArrowLeft className="h-4 w-4" />
            Back to login
          </Link>
        </Card>
      </div>
    </div>
  );
}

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
