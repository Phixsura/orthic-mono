import React, { useState } from 'react'
import { motion } from 'framer-motion'
import {
  Settings,
  Server,
  Gauge,
  Lock,
  Bell,
  CheckCircle,
  AlertCircle,
  Save,
  RotateCcw,
} from 'lucide-react'
import { Card, CardHeader, CardTitle, CardContent } from '@/components/ui/Card'
import { Button } from '@/components/ui/Button'
import { Badge } from '@/components/ui/Badge'
import { Input, Select, Textarea } from '@/components/ui/Input'
import { Tabs } from '@/components/ui/Tabs'
import { Toggle, LabeledToggle } from '@/components/ui/Toggle'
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

export function SystemSettings() {
  const [activeTab, setActiveTab] = useState('general')
  const [hasChanges, setHasChanges] = useState(false)

  // Settings state
  const [settings, setSettings] = useState({
    // General
    orgName: 'Acme Corp',
    timezone: 'Asia/Shanghai',
    apiBaseUrl: 'https://api.acme.com',

    // Quota
    defaultRpm: 60,
    defaultTpm: 100000,
    monthlyTokenLimit: 10000000,
    byokEnabled: true,
    byokFreeQuota: 1000000,
    platformFeeRate: 5,

    // Security
    forceMfa: true,
    sessionTimeout: 24,
    maxConcurrentSessions: 5,
    passwordMinLength: 12,
    passwordExpireDays: 90,
    requireUppercase: true,
    requireLowercase: true,
    requireNumber: true,
    requireSpecial: true,

    // Notifications
    emailEnabled: true,
    wecomEnabled: true,
    dingEnabled: false,
    slackEnabled: false,
  })

  const tabs = [
    { id: 'general', label: '基础配置', icon: <Settings size={16} /> },
    { id: 'quota', label: '配额策略', icon: <Gauge size={16} /> },
    { id: 'security', label: '安全策略', icon: <Lock size={16} /> },
    { id: 'notification', label: '通知设置', icon: <Bell size={16} /> },
  ]

  const updateSetting = (key: string, value: any) => {
    setSettings((prev) => ({ ...prev, [key]: value }))
    setHasChanges(true)
  }

  const handleSave = () => {
    // Simulate save
    setHasChanges(false)
  }

  const handleReset = () => {
    // Reset to defaults
    setHasChanges(false)
  }

  return (
    <div>
      <PageHeader
        title="系统设置"
        description="配置平台参数和全局策略"
        action={
          hasChanges && (
            <div className="flex items-center gap-3">
              <Button variant="secondary" icon={<RotateCcw size={16} />} onClick={handleReset}>
                重置
              </Button>
              <Button icon={<Save size={16} />} onClick={handleSave}>
                保存更改
              </Button>
            </div>
          )
        }
        tabs={<Tabs tabs={tabs} activeTab={activeTab} onChange={setActiveTab} className="mt-4" />}
      />

      <motion.div
        key={activeTab}
        variants={container}
        initial="hidden"
        animate="show"
        className="space-y-6"
      >
        {activeTab === 'general' && (
          <motion.div variants={item}>
            <Card className="p-6">
              <h3 className="font-semibold text-ink-900 mb-6">基础配置</h3>

              <div className="grid grid-cols-2 gap-6 mb-8">
                <Input
                  label="组织名称"
                  value={settings.orgName}
                  onChange={(e) => updateSetting('orgName', e.target.value)}
                />
                <Select
                  label="时区"
                  value={settings.timezone}
                  onChange={(e) => updateSetting('timezone', e.target.value)}
                  options={[
                    { value: 'Asia/Shanghai', label: 'Asia/Shanghai (UTC+8)' },
                    { value: 'America/New_York', label: 'America/New_York (UTC-5)' },
                    { value: 'Europe/London', label: 'Europe/London (UTC+0)' },
                  ]}
                />
              </div>

              <div className="pt-6 border-t border-ink-100">
                <h4 className="font-medium text-ink-900 mb-4 flex items-center gap-2">
                  <Server size={18} />
                  Gateway 配置
                </h4>
                <div className="grid grid-cols-2 gap-6">
                  <Input
                    label="API 基础 URL"
                    value={settings.apiBaseUrl}
                    onChange={(e) => updateSetting('apiBaseUrl', e.target.value)}
                    hint="对外暴露的 API 地址"
                  />
                  <div>
                    <label className="block text-sm font-medium text-ink-700 mb-1.5">
                      健康状态
                    </label>
                    <div className="flex items-center h-[42px] px-4 bg-success-500/5 border border-success-500/20 rounded-lg">
                      <CheckCircle size={16} className="text-success-500 mr-2" />
                      <span className="text-sm font-medium text-success-500">正常运行 (v2.1.0)</span>
                    </div>
                  </div>
                </div>
              </div>
            </Card>
          </motion.div>
        )}

        {activeTab === 'quota' && (
          <>
            <motion.div variants={item}>
              <Card className="p-6">
                <h3 className="font-semibold text-ink-900 mb-2">全局默认配额</h3>
                <p className="text-sm text-ink-500 mb-6">
                  这些限制将应用于所有未单独配置配额的新建 Endpoint
                </p>

                <div className="grid grid-cols-3 gap-6">
                  <Input
                    label="RPM (请求/分)"
                    type="number"
                    value={settings.defaultRpm}
                    onChange={(e) => updateSetting('defaultRpm', parseInt(e.target.value))}
                  />
                  <Input
                    label="TPM (Token/分)"
                    type="number"
                    value={settings.defaultTpm}
                    onChange={(e) => updateSetting('defaultTpm', parseInt(e.target.value))}
                  />
                  <Input
                    label="月度 Token 限制"
                    type="number"
                    value={settings.monthlyTokenLimit}
                    onChange={(e) => updateSetting('monthlyTokenLimit', parseInt(e.target.value))}
                  />
                </div>
              </Card>
            </motion.div>

            <motion.div variants={item}>
              <Card className="p-6">
                <h3 className="font-semibold text-ink-900 mb-6">BYOK 配置</h3>

                <LabeledToggle
                  label="允许用户自带 Key (BYOK)"
                  description="允许用户添加自己的 LLM Provider API Key"
                  checked={settings.byokEnabled}
                  onChange={(checked) => updateSetting('byokEnabled', checked)}
                />

                {settings.byokEnabled && (
                  <div className="grid grid-cols-2 gap-6 mt-6 pt-6 border-t border-ink-100">
                    <Input
                      label="BYOK 免费额度 (Tokens/月)"
                      type="number"
                      value={settings.byokFreeQuota}
                      onChange={(e) => updateSetting('byokFreeQuota', parseInt(e.target.value))}
                      hint="每个 BYOK Provider 的免费额度"
                    />
                    <Input
                      label="平台服务费率 (%)"
                      type="number"
                      value={settings.platformFeeRate}
                      onChange={(e) => updateSetting('platformFeeRate', parseInt(e.target.value))}
                      hint="对 BYOK 请求收取的服务费比例"
                    />
                  </div>
                )}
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
                  认证策略
                </h3>

                <div className="space-y-1 divide-y divide-ink-100">
                  <LabeledToggle
                    label="强制 MFA (多因素认证)"
                    description="要求所有用户在登录时进行二次验证"
                    checked={settings.forceMfa}
                    onChange={(checked) => updateSetting('forceMfa', checked)}
                  />
                </div>

                <div className="grid grid-cols-2 gap-6 mt-6 pt-6 border-t border-ink-100">
                  <Input
                    label="Session 超时时间 (小时)"
                    type="number"
                    value={settings.sessionTimeout}
                    onChange={(e) => updateSetting('sessionTimeout', parseInt(e.target.value))}
                  />
                  <Input
                    label="最大并发 Session 数"
                    type="number"
                    value={settings.maxConcurrentSessions}
                    onChange={(e) => updateSetting('maxConcurrentSessions', parseInt(e.target.value))}
                  />
                </div>
              </Card>
            </motion.div>

            <motion.div variants={item}>
              <Card className="p-6">
                <h3 className="font-semibold text-ink-900 mb-6 flex items-center gap-2">
                  <Lock size={18} />
                  密码策略
                </h3>

                <div className="grid grid-cols-2 gap-6 mb-6">
                  <Input
                    label="最小长度"
                    type="number"
                    value={settings.passwordMinLength}
                    onChange={(e) => updateSetting('passwordMinLength', parseInt(e.target.value))}
                  />
                  <Input
                    label="密码有效期 (天)"
                    type="number"
                    value={settings.passwordExpireDays}
                    onChange={(e) => updateSetting('passwordExpireDays', parseInt(e.target.value))}
                    hint="0 表示永不过期"
                  />
                </div>

                <div className="flex flex-wrap gap-6">
                  {[
                    { key: 'requireUppercase', label: '要求大写字母' },
                    { key: 'requireLowercase', label: '要求小写字母' },
                    { key: 'requireNumber', label: '要求数字' },
                    { key: 'requireSpecial', label: '要求特殊字符' },
                  ].map((req) => (
                    <label key={req.key} className="flex items-center gap-2 cursor-pointer">
                      <input
                        type="checkbox"
                        checked={settings[req.key as keyof typeof settings] as boolean}
                        onChange={(e) => updateSetting(req.key, e.target.checked)}
                        className="rounded text-accent-500 focus:ring-accent-500"
                      />
                      <span className="text-sm text-ink-700">{req.label}</span>
                    </label>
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
                  <Bell size={18} />
                  通知渠道
                </h3>

                <div className="space-y-4">
                  {[
                    { key: 'emailEnabled', name: '邮件通知', detail: 'SMTP: smtp.acme.com' },
                    { key: 'wecomEnabled', name: '企业微信', detail: 'Bot Configured' },
                    { key: 'dingEnabled', name: '钉钉', detail: '未配置' },
                    { key: 'slackEnabled', name: 'Slack', detail: '未配置' },
                  ].map((channel) => (
                    <Card key={channel.key} className="p-4 border border-ink-200">
                      <div className="flex items-center justify-between">
                        <div className="flex items-center gap-3">
                          <div
                            className={`w-2 h-2 rounded-full ${
                              settings[channel.key as keyof typeof settings]
                                ? 'bg-success-500'
                                : 'bg-ink-300'
                            }`}
                          />
                          <div>
                            <p className="font-medium text-ink-900">{channel.name}</p>
                            <p className="text-xs text-ink-500">{channel.detail}</p>
                          </div>
                        </div>
                        <div className="flex items-center gap-4">
                          <Toggle
                            checked={settings[channel.key as keyof typeof settings] as boolean}
                            onChange={(checked) => updateSetting(channel.key, checked)}
                            size="sm"
                          />
                          <Button variant="ghost" size="sm">
                            配置
                          </Button>
                        </div>
                      </div>
                    </Card>
                  ))}
                </div>
              </Card>
            </motion.div>

            <motion.div variants={item}>
              <Card className="p-6">
                <h3 className="font-semibold text-ink-900 mb-6 flex items-center gap-2">
                  <Bell size={18} />
                  通知规则
                </h3>

                <div className="space-y-3">
                  {[
                    { event: '安全告警 (高危)', mail: true, wecom: true, recipient: '组织管理员' },
                    { event: '预算超支', mail: true, wecom: true, recipient: '部门管理员 + 组织管理员' },
                    { event: 'API Key 创建/删除', mail: true, wecom: false, recipient: 'Key 所有者' },
                    { event: '新成员加入', mail: true, wecom: false, recipient: '部门管理员' },
                  ].map((rule) => (
                    <div
                      key={rule.event}
                      className="flex items-center justify-between p-3 hover:bg-ink-50 rounded-lg"
                    >
                      <span className="font-medium text-ink-700">{rule.event}</span>
                      <div className="flex items-center gap-8">
                        <div className="flex items-center gap-4 text-sm">
                          <span className={rule.mail ? 'text-success-500' : 'text-ink-300'}>
                            邮件
                          </span>
                          <span className={rule.wecom ? 'text-success-500' : 'text-ink-300'}>
                            企微
                          </span>
                        </div>
                        <span className="text-sm text-ink-500 w-48 text-right">
                          {rule.recipient}
                        </span>
                      </div>
                    </div>
                  ))}
                </div>
              </Card>
            </motion.div>
          </>
        )}
      </motion.div>
    </div>
  )
}
