import { useState } from 'react'
import { motion } from 'framer-motion'
import { Sparkles, Eye, EyeOff, Mail, Lock, Building2, ArrowRight } from 'lucide-react'
import { Button } from '@/components/ui/Button'
import { Input } from '@/components/ui/Input'

interface LoginProps {
  onLogin: (user: { id: string; name: string; email: string; role: 'executive' | 'manager' | 'employee'; dept: string }) => void
}

// Demo accounts for different roles
const demoAccounts = [
  {
    id: 'usr_exec',
    email: 'ceo@acme.com',
    password: 'demo123',
    name: '王总',
    role: 'executive' as const,
    dept: '总裁办',
    title: 'CEO / 首席执行官',
  },
  {
    id: 'usr_mgr',
    email: 'manager@acme.com',
    password: 'demo123',
    name: '李明',
    role: 'manager' as const,
    dept: '研发中心',
    title: '研发中心负责人',
  },
  {
    id: 'usr_emp',
    email: 'employee@acme.com',
    password: 'demo123',
    name: '张三',
    role: 'employee' as const,
    dept: '研发中心 / AI组',
    title: '高级工程师',
  },
]

export function Login({ onLogin }: LoginProps) {
  const [email, setEmail] = useState('')
  const [password, setPassword] = useState('')
  const [showPassword, setShowPassword] = useState(false)
  const [error, setError] = useState('')
  const [isLoading, setIsLoading] = useState(false)

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault()
    setError('')
    setIsLoading(true)

    // Simulate API call
    setTimeout(() => {
      const account = demoAccounts.find(
        (acc) => acc.email === email && acc.password === password
      )

      if (account) {
        onLogin({
          id: account.id,
          name: account.name,
          email: account.email,
          role: account.role,
          dept: account.dept,
        })
      } else {
        setError('邮箱或密码错误')
      }
      setIsLoading(false)
    }, 800)
  }

  const handleQuickLogin = (account: typeof demoAccounts[0]) => {
    setEmail(account.email)
    setPassword(account.password)
    setIsLoading(true)

    setTimeout(() => {
      onLogin({
        id: account.id,
        name: account.name,
        email: account.email,
        role: account.role,
        dept: account.dept,
      })
    }, 500)
  }

  return (
    <div className="min-h-screen bg-gradient-to-br from-ink-50 via-white to-accent-500/5 flex">
      {/* Left side - Branding */}
      <div className="hidden lg:flex lg:w-1/2 bg-gradient-to-br from-ink-900 via-ink-800 to-ink-900 p-12 flex-col justify-between relative overflow-hidden">
        {/* Background pattern */}
        <div className="absolute inset-0 opacity-10">
          <div className="absolute top-20 left-20 w-72 h-72 bg-accent-500 rounded-full blur-3xl" />
          <div className="absolute bottom-20 right-20 w-96 h-96 bg-accent-600 rounded-full blur-3xl" />
        </div>

        <div className="relative">
          <div className="flex items-center gap-3 mb-16">
            <div className="w-12 h-12 rounded-2xl bg-gradient-to-br from-accent-500 to-accent-700 flex items-center justify-center shadow-lg">
              <Sparkles size={24} className="text-white" />
            </div>
            <div>
              <h1 className="text-white text-2xl font-bold tracking-tight">Orthic AI</h1>
              <p className="text-ink-400 text-sm">Enterprise Gateway</p>
            </div>
          </div>

          <h2 className="text-4xl font-bold text-white leading-tight mb-6">
            企业级 AI 网关<br />
            <span className="text-accent-500">统一管理，安全可控</span>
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
      <div className="flex-1 flex items-center justify-center p-8">
        <div className="w-full max-w-md">
          {/* Mobile logo */}
          <div className="lg:hidden flex items-center gap-3 mb-12 justify-center">
            <div className="w-10 h-10 rounded-xl bg-gradient-to-br from-accent-500 to-accent-700 flex items-center justify-center shadow-lg">
              <Sparkles size={20} className="text-white" />
            </div>
            <h1 className="text-ink-900 text-xl font-bold">Orthic AI</h1>
          </div>

          <div className="mb-8">
            <h2 className="text-2xl font-bold text-ink-900 mb-2">欢迎回来</h2>
            <p className="text-ink-500">登录以继续使用 Orthic AI Gateway</p>
          </div>

          <form onSubmit={handleSubmit} className="space-y-5">
            <Input
              label="邮箱"
              type="email"
              placeholder="your@company.com"
              value={email}
              onChange={(e) => setEmail(e.target.value)}
              icon={<Mail size={18} />}
            />

            <div className="relative">
              <Input
                label="密码"
                type={showPassword ? 'text' : 'password'}
                placeholder="••••••••"
                value={password}
                onChange={(e) => setPassword(e.target.value)}
                icon={<Lock size={18} />}
              />
              <button
                type="button"
                onClick={() => setShowPassword(!showPassword)}
                className="absolute right-3 top-9 text-ink-400 hover:text-ink-600"
              >
                {showPassword ? <EyeOff size={18} /> : <Eye size={18} />}
              </button>
            </div>

            {error && (
              <p className="text-sm text-error-500">{error}</p>
            )}

            <div className="flex items-center justify-between">
              <label className="flex items-center gap-2 cursor-pointer">
                <input type="checkbox" className="rounded text-accent-500 focus:ring-accent-500" />
                <span className="text-sm text-ink-600">记住我</span>
              </label>
              <a href="#" className="text-sm text-accent-500 hover:underline">
                忘记密码?
              </a>
            </div>

            <Button
              type="submit"
              className="w-full"
              disabled={!email || !password || isLoading}
            >
              {isLoading ? '登录中...' : '登录'}
            </Button>
          </form>

          <div className="mt-8">
            <div className="relative">
              <div className="absolute inset-0 flex items-center">
                <div className="w-full border-t border-ink-200" />
              </div>
              <div className="relative flex justify-center text-sm">
                <span className="px-4 bg-white text-ink-500">或使用演示账号</span>
              </div>
            </div>

            <div className="mt-6 space-y-3">
              {demoAccounts.map((account) => (
                <button
                  key={account.id}
                  onClick={() => handleQuickLogin(account)}
                  className="w-full flex items-center gap-4 p-4 border border-ink-200 rounded-xl hover:border-accent-500 hover:bg-accent-500/5 transition-all group"
                >
                  <div className={`w-10 h-10 rounded-full flex items-center justify-center text-white font-bold ${
                    account.role === 'executive'
                      ? 'bg-gradient-to-br from-warning-500 to-error-500'
                      : account.role === 'manager'
                      ? 'bg-gradient-to-br from-accent-500 to-accent-700'
                      : 'bg-gradient-to-br from-success-500 to-success-600'
                  }`}>
                    {account.name[0]}
                  </div>
                  <div className="flex-1 text-left">
                    <p className="font-medium text-ink-900">{account.name}</p>
                    <p className="text-xs text-ink-500">{account.title}</p>
                  </div>
                  <div className="flex items-center gap-2 text-ink-400 group-hover:text-accent-500 transition-colors">
                    <span className="text-xs">{account.email}</span>
                    <ArrowRight size={16} />
                  </div>
                </button>
              ))}
            </div>
          </div>

          <p className="mt-8 text-center text-xs text-ink-400">
            登录即表示您同意我们的 <a href="#" className="text-accent-500 hover:underline">服务条款</a> 和 <a href="#" className="text-accent-500 hover:underline">隐私政策</a>
          </p>
        </div>
      </div>
    </div>
  )
}
