import React, { useState } from 'react'
import { motion } from 'framer-motion'
import {
  User,
  Shield,
  Bell,
  Key,
  Smartphone,
  Mail,
  Lock,
  Eye,
  EyeOff,
  Check,
  Copy,
  RefreshCw,
  Trash2,
  Plus,
  AlertTriangle,
} from 'lucide-react'
import { Card, CardHeader, CardTitle, CardContent } from '@/components/ui/Card'
import { Button } from '@/components/ui/Button'
import { Badge } from '@/components/ui/Badge'
import { Input, Select } from '@/components/ui/Input'
import { Tabs } from '@/components/ui/Tabs'
import { Toggle, LabeledToggle } from '@/components/ui/Toggle'
import { Modal, ModalHeader, ModalBody, ModalFooter } from '@/components/ui/Modal'
import { PageHeader } from '@/components/layout/PageHeader'

const container = {
  hidden: { opacity: 0 },
  show: {
    opacity: 1,
    transition: { staggerChildren: 0.05 },
  },
}

const item = {
  hidden: { opacity: 0, y: 16 },
  show: { opacity: 1, y: 0 },
}

export function PersonalSettings() {
  const [activeTab, setActiveTab] = useState('profile')
  const [showChangePassword, setShowChangePassword] = useState(false)
  const [showSetupMfa, setShowSetupMfa] = useState(false)
  const [showCurrentPassword, setShowCurrentPassword] = useState(false)
  const [showNewPassword, setShowNewPassword] = useState(false)
  const [mfaStep, setMfaStep] = useState(1)
  const [mfaCode, setMfaCode] = useState('')

  // Profile state
  const [profile, setProfile] = useState({
    name: '张三',
    email: 'zhangsan@acme.com',
    phone: '+86 138****1234',
    department: '技术部 / AI 平台组',
    role: '部门管理员',
    avatar: '',
    language: 'zh-CN',
    theme: 'system',
  })

  // Security state
  const [security, setSecurity] = useState({
    mfaEnabled: false,
    mfaMethod: 'totp',
    passwordLastChanged: '2024-01-15',
    sessions: [
      { id: '1', device: 'Chrome on macOS', location: '上海', ip: '192.168.1.xxx', current: true, lastActive: '当前' },
      { id: '2', device: 'iPhone App', location: '上海', ip: '192.168.1.xxx', current: false, lastActive: '2小时前' },
      { id: '3', device: 'Chrome on Windows', location: '北京', ip: '10.0.0.xxx', current: false, lastActive: '3天前' },
    ],
  })

  // Notification preferences
  const [notifications, setNotifications] = useState({
    emailQuotaWarning: true,
    emailSecurityAlert: true,
    emailWeeklyReport: true,
    emailSystemAnnounce: false,
    pushQuotaWarning: true,
    pushSecurityAlert: true,
    wecomEnabled: true,
  })

  // Personal API Keys
  const [apiKeys, setApiKeys] = useState([
    { id: '1', name: '开发测试', prefix: 'sk-air-dev-****', created: '2024-01-20', lastUsed: '今天', status: 'active' },
    { id: '2', name: '本地调试', prefix: 'sk-air-local-****', created: '2024-02-01', lastUsed: '昨天', status: 'active' },
  ])

  const tabs = [
    { id: 'profile', label: '个人资料', icon: <User size={16} /> },
    { id: 'security', label: '账号安全', icon: <Shield size={16} /> },
    { id: 'notification', label: '通知偏好', icon: <Bell size={16} /> },
    { id: 'apikeys', label: '我的 API Key', icon: <Key size={16} /> },
  ]

  const updateProfile = (key: string, value: any) => {
    setProfile((prev) => ({ ...prev, [key]: value }))
  }

  const updateNotification = (key: string, value: boolean) => {
    setNotifications((prev) => ({ ...prev, [key]: value }))
  }

  const revokeSession = (sessionId: string) => {
    setSecurity((prev) => ({
      ...prev,
      sessions: prev.sessions.filter((s) => s.id !== sessionId),
    }))
  }

  const deleteApiKey = (keyId: string) => {
    setApiKeys((prev) => prev.filter((k) => k.id !== keyId))
  }

  return (
    <div>
      <PageHeader
        title="个人设置"
        description="管理您的账号信息和偏好设置"
        tabs={<Tabs tabs={tabs} activeTab={activeTab} onChange={setActiveTab} className="mt-4" />}
      />

      <motion.div
        key={activeTab}
        variants={container}
        initial="hidden"
        animate="show"
        className="space-y-6"
      >
        {activeTab === 'profile' && (
          <>
            <motion.div variants={item}>
              <Card className="p-6">
                <h3 className="font-semibold text-ink-900 mb-6">基本信息</h3>

                <div className="flex items-start gap-8 mb-8">
                  <div className="relative">
                    <div className="w-24 h-24 rounded-full bg-gradient-to-br from-accent-500 to-accent-600 flex items-center justify-center text-white text-3xl font-semibold">
                      {profile.name.charAt(0)}
                    </div>
                    <button className="absolute bottom-0 right-0 w-8 h-8 bg-white rounded-full shadow-sm flex items-center justify-center hover:bg-ink-50 transition-colors">
                      <RefreshCw size={14} className="text-ink-600" />
                    </button>
                  </div>

                  <div className="flex-1 grid grid-cols-2 gap-6">
                    <Input
                      label="姓名"
                      value={profile.name}
                      onChange={(e) => updateProfile('name', e.target.value)}
                    />
                    <Input label="邮箱" value={profile.email} disabled hint="邮箱不可修改" />
                    <Input
                      label="手机号"
                      value={profile.phone}
                      onChange={(e) => updateProfile('phone', e.target.value)}
                    />
                    <Input label="所属部门" value={profile.department} disabled />
                  </div>
                </div>

                <div className="pt-6 border-t border-ink-100">
                  <h4 className="font-medium text-ink-900 mb-4">角色与权限</h4>
                  <div className="flex items-center gap-3">
                    <Badge variant="info">{profile.role}</Badge>
                    <span className="text-sm text-ink-500">
                      拥有部门级管理权限，可管理组内成员和 API Key
                    </span>
                  </div>
                </div>
              </Card>
            </motion.div>

            <motion.div variants={item}>
              <Card className="p-6">
                <h3 className="font-semibold text-ink-900 mb-6">显示偏好</h3>

                <div className="grid grid-cols-2 gap-6">
                  <Select
                    label="语言"
                    value={profile.language}
                    onChange={(e) => updateProfile('language', e.target.value)}
                    options={[
                      { value: 'zh-CN', label: '简体中文' },
                      { value: 'en-US', label: 'English (US)' },
                      { value: 'ja-JP', label: '日本語' },
                    ]}
                  />
                  <Select
                    label="主题"
                    value={profile.theme}
                    onChange={(e) => updateProfile('theme', e.target.value)}
                    options={[
                      { value: 'system', label: '跟随系统' },
                      { value: 'light', label: '浅色模式' },
                      { value: 'dark', label: '深色模式' },
                    ]}
                  />
                </div>
              </Card>
            </motion.div>
          </>
        )}

        {activeTab === 'security' && (
          <>
            <motion.div variants={item}>
              <Card className="p-6">
                <h3 className="font-semibold text-ink-900 mb-6 flex items-center gap-2">
                  <Lock size={18} />
                  密码管理
                </h3>

                <div className="flex items-center justify-between p-4 bg-ink-50 rounded-lg">
                  <div>
                    <p className="font-medium text-ink-900">登录密码</p>
                    <p className="text-sm text-ink-500">
                      上次修改: {security.passwordLastChanged}
                    </p>
                  </div>
                  <Button variant="secondary" onClick={() => setShowChangePassword(true)}>
                    修改密码
                  </Button>
                </div>
              </Card>
            </motion.div>

            <motion.div variants={item}>
              <Card className="p-6">
                <h3 className="font-semibold text-ink-900 mb-6 flex items-center gap-2">
                  <Smartphone size={18} />
                  多因素认证 (MFA)
                </h3>

                {security.mfaEnabled ? (
                  <div className="flex items-center justify-between p-4 bg-success-500/5 border border-success-500/20 rounded-lg">
                    <div className="flex items-center gap-3">
                      <div className="w-10 h-10 rounded-full bg-success-500/10 flex items-center justify-center">
                        <Check size={20} className="text-success-500" />
                      </div>
                      <div>
                        <p className="font-medium text-ink-900">MFA 已启用</p>
                        <p className="text-sm text-ink-500">使用 TOTP 验证器应用</p>
                      </div>
                    </div>
                    <Button variant="secondary" onClick={() => setSecurity((prev) => ({ ...prev, mfaEnabled: false }))}>
                      关闭 MFA
                    </Button>
                  </div>
                ) : (
                  <div className="flex items-center justify-between p-4 bg-warning-500/5 border border-warning-500/20 rounded-lg">
                    <div className="flex items-center gap-3">
                      <div className="w-10 h-10 rounded-full bg-warning-500/10 flex items-center justify-center">
                        <AlertTriangle size={20} className="text-warning-500" />
                      </div>
                      <div>
                        <p className="font-medium text-ink-900">MFA 未启用</p>
                        <p className="text-sm text-ink-500">建议开启以增强账号安全</p>
                      </div>
                    </div>
                    <Button onClick={() => setShowSetupMfa(true)}>启用 MFA</Button>
                  </div>
                )}
              </Card>
            </motion.div>

            <motion.div variants={item}>
              <Card className="p-6">
                <div className="flex items-center justify-between mb-6">
                  <h3 className="font-semibold text-ink-900 flex items-center gap-2">
                    <Shield size={18} />
                    活跃会话
                  </h3>
                  <Button variant="ghost" size="sm" className="text-error-500">
                    登出所有其他设备
                  </Button>
                </div>

                <div className="space-y-3">
                  {security.sessions.map((session) => (
                    <div
                      key={session.id}
                      className="flex items-center justify-between p-4 border border-ink-200 rounded-lg"
                    >
                      <div className="flex items-center gap-4">
                        <div className="w-10 h-10 rounded-full bg-ink-100 flex items-center justify-center">
                          {session.device.includes('iPhone') ? (
                            <Smartphone size={18} className="text-ink-600" />
                          ) : (
                            <Shield size={18} className="text-ink-600" />
                          )}
                        </div>
                        <div>
                          <div className="flex items-center gap-2">
                            <p className="font-medium text-ink-900">{session.device}</p>
                            {session.current && (
                              <Badge variant="success" size="sm">
                                当前设备
                              </Badge>
                            )}
                          </div>
                          <p className="text-sm text-ink-500">
                            {session.location} · {session.ip} · {session.lastActive}
                          </p>
                        </div>
                      </div>
                      {!session.current && (
                        <Button
                          variant="ghost"
                          size="sm"
                          onClick={() => revokeSession(session.id)}
                          className="text-error-500"
                        >
                          撤销
                        </Button>
                      )}
                    </div>
                  ))}
                </div>
              </Card>
            </motion.div>
          </>
        )}

        {activeTab === 'notification' && (
          <>
            <motion.div variants={item}>
              <Card className="p-6">
                <h3 className="font-semibold text-ink-900 mb-6 flex items-center gap-2">
                  <Mail size={18} />
                  邮件通知
                </h3>

                <div className="space-y-1 divide-y divide-ink-100">
                  <LabeledToggle
                    label="配额预警"
                    description="当 Token 使用量达到预算阈值时发送邮件提醒"
                    checked={notifications.emailQuotaWarning}
                    onChange={(checked) => updateNotification('emailQuotaWarning', checked)}
                  />
                  <LabeledToggle
                    label="安全告警"
                    description="账号异常登录、API Key 泄露风险等安全事件"
                    checked={notifications.emailSecurityAlert}
                    onChange={(checked) => updateNotification('emailSecurityAlert', checked)}
                  />
                  <LabeledToggle
                    label="周报摘要"
                    description="每周发送使用量和成本分析报告"
                    checked={notifications.emailWeeklyReport}
                    onChange={(checked) => updateNotification('emailWeeklyReport', checked)}
                  />
                  <LabeledToggle
                    label="系统公告"
                    description="平台更新、维护通知等系统消息"
                    checked={notifications.emailSystemAnnounce}
                    onChange={(checked) => updateNotification('emailSystemAnnounce', checked)}
                  />
                </div>
              </Card>
            </motion.div>

            <motion.div variants={item}>
              <Card className="p-6">
                <h3 className="font-semibold text-ink-900 mb-6 flex items-center gap-2">
                  <Smartphone size={18} />
                  推送通知
                </h3>

                <div className="space-y-1 divide-y divide-ink-100">
                  <LabeledToggle
                    label="配额预警推送"
                    description="通过浏览器推送配额相关告警"
                    checked={notifications.pushQuotaWarning}
                    onChange={(checked) => updateNotification('pushQuotaWarning', checked)}
                  />
                  <LabeledToggle
                    label="安全告警推送"
                    description="通过浏览器推送安全相关告警"
                    checked={notifications.pushSecurityAlert}
                    onChange={(checked) => updateNotification('pushSecurityAlert', checked)}
                  />
                </div>
              </Card>
            </motion.div>

            <motion.div variants={item}>
              <Card className="p-6">
                <h3 className="font-semibold text-ink-900 mb-6 flex items-center gap-2">
                  <Bell size={18} />
                  企业微信通知
                </h3>

                <LabeledToggle
                  label="启用企业微信通知"
                  description="通过企业微信机器人接收重要告警"
                  checked={notifications.wecomEnabled}
                  onChange={(checked) => updateNotification('wecomEnabled', checked)}
                />

                {notifications.wecomEnabled && (
                  <div className="mt-4 p-4 bg-ink-50 rounded-lg">
                    <p className="text-sm text-ink-600">
                      已绑定企业微信账号: zhangsan@acme.com
                    </p>
                  </div>
                )}
              </Card>
            </motion.div>
          </>
        )}

        {activeTab === 'apikeys' && (
          <>
            <motion.div variants={item}>
              <Card className="p-6">
                <div className="flex items-center justify-between mb-6">
                  <div>
                    <h3 className="font-semibold text-ink-900">我的 API Key</h3>
                    <p className="text-sm text-ink-500 mt-1">
                      个人 API Key 仅供您自己使用，配额从您所属部门扣除
                    </p>
                  </div>
                  <Button icon={<Plus size={16} />}>创建 Key</Button>
                </div>

                <div className="space-y-3">
                  {apiKeys.map((key) => (
                    <div
                      key={key.id}
                      className="flex items-center justify-between p-4 border border-ink-200 rounded-lg hover:border-ink-300 transition-colors"
                    >
                      <div className="flex items-center gap-4">
                        <div className="w-10 h-10 rounded-full bg-accent-500/10 flex items-center justify-center">
                          <Key size={18} className="text-accent-500" />
                        </div>
                        <div>
                          <div className="flex items-center gap-2">
                            <p className="font-medium text-ink-900">{key.name}</p>
                            <Badge variant="success" size="sm">
                              活跃
                            </Badge>
                          </div>
                          <div className="flex items-center gap-3 mt-1">
                            <code className="text-xs text-ink-500 bg-ink-100 px-2 py-0.5 rounded">
                              {key.prefix}
                            </code>
                            <span className="text-xs text-ink-400">
                              创建于 {key.created} · 最近使用 {key.lastUsed}
                            </span>
                          </div>
                        </div>
                      </div>
                      <div className="flex items-center gap-2">
                        <Button variant="ghost" size="sm" icon={<Copy size={14} />}>
                          复制
                        </Button>
                        <Button
                          variant="ghost"
                          size="sm"
                          icon={<Trash2 size={14} />}
                          className="text-error-500"
                          onClick={() => deleteApiKey(key.id)}
                        >
                          删除
                        </Button>
                      </div>
                    </div>
                  ))}
                </div>
              </Card>
            </motion.div>

            <motion.div variants={item}>
              <Card className="p-6 bg-ink-50 border-ink-200">
                <div className="flex items-start gap-4">
                  <div className="w-10 h-10 rounded-full bg-accent-500/10 flex items-center justify-center flex-shrink-0">
                    <Shield size={18} className="text-accent-500" />
                  </div>
                  <div>
                    <h4 className="font-medium text-ink-900 mb-1">API Key 安全提示</h4>
                    <ul className="text-sm text-ink-600 space-y-1">
                      <li>• 请勿将 API Key 提交到代码仓库或公开分享</li>
                      <li>• 建议为不同用途创建独立的 Key，便于管理和追踪</li>
                      <li>• 如果怀疑 Key 泄露，请立即删除并创建新的</li>
                      <li>• 可以在部门配额范围内使用，超出后将被限流</li>
                    </ul>
                  </div>
                </div>
              </Card>
            </motion.div>
          </>
        )}
      </motion.div>

      {/* Change Password Modal */}
      <Modal isOpen={showChangePassword} onClose={() => setShowChangePassword(false)} size="sm">
        <ModalHeader onClose={() => setShowChangePassword(false)}>修改密码</ModalHeader>
        <ModalBody>
          <div className="space-y-4">
            <div className="relative">
              <Input
                label="当前密码"
                type={showCurrentPassword ? 'text' : 'password'}
                placeholder="请输入当前密码"
              />
              <button
                type="button"
                onClick={() => setShowCurrentPassword(!showCurrentPassword)}
                className="absolute right-3 top-8 text-ink-400 hover:text-ink-600"
              >
                {showCurrentPassword ? <EyeOff size={18} /> : <Eye size={18} />}
              </button>
            </div>
            <div className="relative">
              <Input
                label="新密码"
                type={showNewPassword ? 'text' : 'password'}
                placeholder="请输入新密码"
                hint="至少 12 位，包含大小写字母、数字和特殊字符"
              />
              <button
                type="button"
                onClick={() => setShowNewPassword(!showNewPassword)}
                className="absolute right-3 top-8 text-ink-400 hover:text-ink-600"
              >
                {showNewPassword ? <EyeOff size={18} /> : <Eye size={18} />}
              </button>
            </div>
            <Input label="确认新密码" type="password" placeholder="请再次输入新密码" />
          </div>
        </ModalBody>
        <ModalFooter>
          <Button variant="secondary" onClick={() => setShowChangePassword(false)}>
            取消
          </Button>
          <Button onClick={() => setShowChangePassword(false)}>确认修改</Button>
        </ModalFooter>
      </Modal>

      {/* Setup MFA Modal */}
      <Modal isOpen={showSetupMfa} onClose={() => { setShowSetupMfa(false); setMfaStep(1); }} size="sm">
        <ModalHeader onClose={() => { setShowSetupMfa(false); setMfaStep(1); }}>启用 MFA</ModalHeader>
        <ModalBody>
          {mfaStep === 1 && (
            <div className="text-center">
              <div className="mb-6">
                <p className="text-sm text-ink-600 mb-4">
                  使用 Google Authenticator、Microsoft Authenticator 或其他 TOTP 应用扫描二维码
                </p>
                <div className="w-48 h-48 mx-auto bg-ink-100 rounded-lg flex items-center justify-center">
                  <span className="text-ink-400 text-sm">QR Code</span>
                </div>
              </div>
              <div className="p-3 bg-ink-50 rounded-lg">
                <p className="text-xs text-ink-500 mb-1">或手动输入密钥:</p>
                <code className="text-sm font-mono text-ink-900">JBSW Y3DP EHPK 3PXP</code>
              </div>
            </div>
          )}
          {mfaStep === 2 && (
            <div>
              <p className="text-sm text-ink-600 mb-4">请输入验证器应用显示的 6 位验证码</p>
              <Input
                label="验证码"
                value={mfaCode}
                onChange={(e) => setMfaCode(e.target.value)}
                placeholder="000000"
                className="text-center text-2xl tracking-widest"
              />
            </div>
          )}
        </ModalBody>
        <ModalFooter>
          <Button variant="secondary" onClick={() => { setShowSetupMfa(false); setMfaStep(1); }}>
            取消
          </Button>
          {mfaStep === 1 ? (
            <Button onClick={() => setMfaStep(2)}>下一步</Button>
          ) : (
            <Button
              onClick={() => {
                setSecurity((prev) => ({ ...prev, mfaEnabled: true }))
                setShowSetupMfa(false)
                setMfaStep(1)
                setMfaCode('')
              }}
            >
              验证并启用
            </Button>
          )}
        </ModalFooter>
      </Modal>
    </div>
  )
}
