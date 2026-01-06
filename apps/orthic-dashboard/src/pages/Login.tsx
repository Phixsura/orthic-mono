import { useState } from 'react';
import { useNavigate, Link } from 'react-router-dom';
import { useAuthStore } from '@/stores/auth';
import { authApi, AuthResponse, MfaRequiredResponse } from '@/api/auth';
import { Button, Input } from '@/components/ui';
import { Eye, EyeOff, Mail, Lock, Sparkles, ArrowRight } from 'lucide-react';
import toast from 'react-hot-toast';

// Demo accounts for quick login
const demoAccounts = [
  {
    email: 'admin@orthic.local',
    password: 'AdminPass123',
    name: '管理员',
    title: '系统管理员',
    role: 'admin' as const,
  },
];

export function LoginPage() {
  const navigate = useNavigate();
  const setAuth = useAuthStore((state) => state.setAuth);

  const [email, setEmail] = useState('');
  const [password, setPassword] = useState('');
  const [showPassword, setShowPassword] = useState(false);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState('');

  // MFA state
  const [mfaRequired, setMfaRequired] = useState(false);
  const [mfaToken, setMfaToken] = useState('');
  const [mfaCode, setMfaCode] = useState('');

  const handleLogin = async (e: React.FormEvent) => {
    e.preventDefault();
    setError('');
    setLoading(true);

    try {
      const response = await authApi.login({ email, password });

      if ('mfa_required' in response && response.mfa_required) {
        setMfaRequired(true);
        setMfaToken((response as MfaRequiredResponse).mfa_token);
        setLoading(false);
        return;
      }

      const authResponse = response as AuthResponse;
      setAuth(authResponse);

      // Fetch organizations after login
      const orgs = await authApi.getOrganizations();
      useAuthStore.getState().setOrganizations(orgs);

      toast.success('登录成功！');
      navigate('/');
    } catch (err) {
      setError('邮箱或密码错误，请重试。');
    } finally {
      setLoading(false);
    }
  };

  const handleMfaVerify = async (e: React.FormEvent) => {
    e.preventDefault();
    setError('');
    setLoading(true);

    try {
      const response = await authApi.verifyMfa({ mfa_token: mfaToken, code: mfaCode });
      setAuth(response);

      const orgs = await authApi.getOrganizations();
      useAuthStore.getState().setOrganizations(orgs);

      toast.success('登录成功！');
      navigate('/');
    } catch {
      setError('验证码错误，请重试。');
    } finally {
      setLoading(false);
    }
  };

  const handleQuickLogin = (account: (typeof demoAccounts)[0]) => {
    setEmail(account.email);
    setPassword(account.password);
  };

  return (
    <div className="min-h-screen bg-gradient-to-br from-primary-50 via-white to-primary-100 flex">
      {/* Left side - Branding */}
      <div className="hidden lg:flex lg:w-1/2 bg-gradient-to-br from-ink-900 via-ink-800 to-ink-900 p-12 flex-col justify-between relative overflow-hidden">
        {/* Background pattern */}
        <div className="absolute inset-0 opacity-10">
          <div className="absolute top-20 left-20 w-72 h-72 bg-primary-500 rounded-full blur-3xl" />
          <div className="absolute bottom-20 right-20 w-96 h-96 bg-primary-600 rounded-full blur-3xl" />
        </div>

        <div className="relative">
          <div className="flex items-center gap-3 mb-16">
            <div className="w-12 h-12 rounded-2xl bg-gradient-to-br from-primary-500 to-primary-700 flex items-center justify-center shadow-lg">
              <Sparkles size={24} className="text-white" />
            </div>
            <div>
              <h1 className="text-white text-2xl font-bold tracking-tight">Orthic AI</h1>
              <p className="text-ink-400 text-sm">Enterprise Gateway</p>
            </div>
          </div>

          <h2 className="text-4xl font-bold text-white leading-tight mb-6">
            企业级 AI 网关
            <br />
            <span className="text-primary-500">统一管理，安全可控</span>
          </h2>
          <p className="text-ink-400 text-lg leading-relaxed max-w-md">
            统一多模型接入、智能配额管理、完善的权限体系，为企业 AI 应用提供安全、高效、可观测的基础设施。
          </p>
        </div>

        <div className="relative">
          <div className="grid grid-cols-3 gap-6 text-center">
            <div>
              <p className="text-3xl font-bold text-white">500+</p>
              <p className="text-ink-500 text-sm">企业用户</p>
            </div>
            <div>
              <p className="text-3xl font-bold text-white">10M+</p>
              <p className="text-ink-500 text-sm">日均请求</p>
            </div>
            <div>
              <p className="text-3xl font-bold text-white">99.9%</p>
              <p className="text-ink-500 text-sm">可用性</p>
            </div>
          </div>
        </div>
      </div>

      {/* Right side - Login form */}
      <div className="flex-1 flex items-center justify-center p-8 relative overflow-hidden">
        {/* Decorative background elements */}
        <div className="absolute top-10 right-10 w-32 h-32 bg-primary-200 rounded-full blur-3xl opacity-50" />
        <div className="absolute bottom-10 left-10 w-40 h-40 bg-primary-300 rounded-full blur-3xl opacity-40" />
        <div className="absolute top-1/2 right-0 w-24 h-24 bg-primary-100 rounded-full blur-2xl opacity-60" />

        <div className="w-full max-w-md relative z-10">
          {/* Mobile logo */}
          <div className="lg:hidden flex flex-col items-center gap-4 mb-12">
            <div className="w-16 h-16 rounded-2xl bg-gradient-to-br from-primary-500 to-primary-700 flex items-center justify-center shadow-xl shadow-primary-500/30">
              <Sparkles size={32} className="text-white" />
            </div>
            <div className="text-center">
              <h1 className="text-ink-900 text-2xl font-bold">Orthic AI</h1>
              <p className="text-primary-600 text-sm font-medium">Enterprise Gateway</p>
            </div>
          </div>

          <div className="mb-8">
            <h2 className="text-2xl font-bold text-ink-900 mb-2">
              {mfaRequired ? '两步验证' : '欢迎回来'}
            </h2>
            <p className="text-ink-500">
              {mfaRequired ? '请输入验证码' : '登录以继续使用 Orthic AI Gateway'}
            </p>
          </div>

          {/* Error Message */}
          {error && (
            <div className="mb-4 flex items-center gap-2 rounded-lg bg-error-50 p-3 text-sm text-error-600 border border-error-100">
              {error}
            </div>
          )}

          {!mfaRequired ? (
            // Login Form
            <form onSubmit={handleLogin} className="space-y-5">
              <Input
                type="email"
                label="邮箱"
                placeholder="your@company.com"
                value={email}
                onChange={(e) => setEmail(e.target.value)}
                required
                autoComplete="email"
                leftIcon={<Mail size={18} />}
              />

              <div className="relative">
                <Input
                  type={showPassword ? 'text' : 'password'}
                  label="密码"
                  placeholder="输入密码"
                  value={password}
                  onChange={(e) => setPassword(e.target.value)}
                  required
                  autoComplete="current-password"
                  leftIcon={<Lock size={18} />}
                  rightIcon={
                    <button
                      type="button"
                      onClick={() => setShowPassword(!showPassword)}
                      className="text-gray-400 hover:text-gray-600"
                    >
                      {showPassword ? <EyeOff size={18} /> : <Eye size={18} />}
                    </button>
                  }
                />
              </div>

              <div className="flex items-center justify-between">
                <label className="flex items-center gap-2 cursor-pointer">
                  <input
                    type="checkbox"
                    className="rounded text-primary-500 focus:ring-primary-500"
                  />
                  <span className="text-sm text-ink-600">记住我</span>
                </label>
                <Link
                  to="/forgot-password"
                  className="text-sm text-primary-500 hover:underline"
                >
                  忘记密码?
                </Link>
              </div>

              <Button
                type="submit"
                className="w-full bg-gradient-to-r from-primary-600 to-primary-700 hover:from-primary-700 hover:to-primary-800 shadow-lg shadow-primary-500/25"
                loading={loading}
                disabled={!email || !password}
              >
                {loading ? '登录中...' : '登录'}
              </Button>
            </form>
          ) : (
            // MFA Form
            <form onSubmit={handleMfaVerify} className="space-y-5">
              <p className="text-sm text-ink-600">
                请输入您的验证器应用中的 6 位数字验证码。
              </p>

              <Input
                type="text"
                placeholder="000000"
                value={mfaCode}
                onChange={(e) => setMfaCode(e.target.value.replace(/\D/g, '').slice(0, 6))}
                required
                maxLength={6}
                className="text-center text-2xl tracking-widest"
              />

              <Button
                type="submit"
                className="w-full bg-gradient-to-r from-primary-600 to-primary-700 hover:from-primary-700 hover:to-primary-800 shadow-lg shadow-primary-500/25"
                loading={loading}
              >
                验证
              </Button>

              <button
                type="button"
                onClick={() => {
                  setMfaRequired(false);
                  setMfaCode('');
                  setMfaToken('');
                }}
                className="w-full text-sm text-ink-500 hover:text-ink-700"
              >
                返回登录
              </button>
            </form>
          )}

          {/* Demo Accounts */}
          {!mfaRequired && (
            <div className="mt-8">
              <div className="relative">
                <div className="absolute inset-0 flex items-center">
                  <div className="w-full border-t border-ink-200" />
                </div>
                <div className="relative flex justify-center text-sm">
                  <span className="px-4 bg-white text-ink-500">快速登录</span>
                </div>
              </div>

              <div className="mt-6 space-y-3">
                {demoAccounts.map((account) => (
                  <button
                    key={account.email}
                    type="button"
                    onClick={() => handleQuickLogin(account)}
                    className="w-full flex items-center gap-4 p-4 border-2 border-ink-200 rounded-xl hover:border-primary-500 hover:bg-primary-50 hover:shadow-md hover:shadow-primary-500/10 transition-all group"
                  >
                    <div className="w-10 h-10 rounded-full flex items-center justify-center text-white font-bold bg-gradient-to-br from-primary-500 to-primary-700">
                      {account.name[0]}
                    </div>
                    <div className="flex-1 text-left">
                      <p className="font-medium text-ink-900">{account.name}</p>
                      <p className="text-xs text-ink-500">{account.title}</p>
                    </div>
                    <div className="flex items-center gap-2 text-ink-400 group-hover:text-primary-500 transition-colors">
                      <span className="text-xs">{account.email}</span>
                      <ArrowRight size={16} />
                    </div>
                  </button>
                ))}
              </div>
            </div>
          )}

          {/* Register Link */}
          {!mfaRequired && (
            <p className="mt-6 text-center text-sm text-ink-500">
              没有账号？{' '}
              <Link
                to="/register"
                className="font-medium text-primary-500 hover:underline"
              >
                注册
              </Link>
            </p>
          )}

          <p className="mt-8 text-center text-xs text-ink-400">
            登录即表示您同意我们的{' '}
            <a href="#" className="text-primary-500 hover:underline">
              服务条款
            </a>{' '}
            和{' '}
            <a href="#" className="text-primary-500 hover:underline">
              隐私政策
            </a>
          </p>
        </div>
      </div>
    </div>
  );
}
