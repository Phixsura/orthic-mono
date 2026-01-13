import React, { useState } from 'react'
import { motion } from 'framer-motion'
import {
  Shield,
  AlertTriangle,
  AlertCircle,
  Lock,
  Key,
  Globe,
  CheckCircle,
  XCircle,
  Plus,
  Download,
  Edit2,
  Trash2,
  Eye,
  Clock,
  MapPin,
  Monitor,
  Smartphone,
} from 'lucide-react'
import { Card, CardHeader, CardTitle, CardContent } from '@/components/ui/Card'
import { Button } from '@/components/ui/Button'
import { Badge } from '@/components/ui/Badge'
import { Progress } from '@/components/ui/Progress'
import { Tabs } from '@/components/ui/Tabs'
import { Toggle, LabeledToggle } from '@/components/ui/Toggle'
import { Modal, ModalFooter } from '@/components/ui/Modal'
import { Input, Select, Textarea } from '@/components/ui/Input'
import {
  Table,
  TableHeader,
  TableBody,
  TableRow,
  TableHead,
  TableCell,
} from '@/components/ui/Table'
import { PageHeader } from '@/components/layout/PageHeader'
import { auditLogs, securityAlerts, alertRules as initialAlertRules, ssoProviders } from '@/lib/mockData'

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

const authMethods = [
  { name: 'SSO (企业微信/Azure)', percentage: 72, color: 'bg-accent-500' },
  { name: '密码 + MFA', percentage: 18, color: 'bg-success-500' },
  { name: '仅密码 (弱安全)', percentage: 8, color: 'bg-warning-500' },
  { name: '社交登录', percentage: 2, color: 'bg-ink-400' },
]

export function SecurityCenter() {
  const [activeTab, setActiveTab] = useState('overview')
  const [alertRules, setAlertRules] = useState(initialAlertRules)
  const [isAddRuleModalOpen, setIsAddRuleModalOpen] = useState(false)
  const [isAddSsoModalOpen, setIsAddSsoModalOpen] = useState(false)
  const [newRule, setNewRule] = useState({
    name: '',
    condition: '',
    action: '',
    enabled: true,
  })

  const tabs = [
    { id: 'overview', label: '安全概览' },
    { id: 'sso', label: 'SSO 配置' },
    { id: 'audit', label: '审计日志' },
    { id: 'alerts', label: '告警规则' },
  ]

  const handleAddRule = () => {
    const rule = {
      id: Date.now(),
      ...newRule,
    }
    setAlertRules((prev) => [...prev, rule])
    setIsAddRuleModalOpen(false)
    setNewRule({ name: '', condition: '', action: '', enabled: true })
  }

  const toggleRuleEnabled = (id: number) => {
    setAlertRules((prev) =>
      prev.map((r) => (r.id === id ? { ...r, enabled: !r.enabled } : r))
    )
  }

  const deleteRule = (id: number) => {
    if (window.confirm('确定要删除这条告警规则吗？')) {
      setAlertRules((prev) => prev.filter((r) => r.id !== id))
    }
  }

  return (
    <div>
      <PageHeader
        title="安全中心"
        description="管理身份认证、审计日志和安全策略"
        tabs={<Tabs tabs={tabs} activeTab={activeTab} onChange={setActiveTab} className="mt-4" />}
      />

      <motion.div
        key={activeTab}
        variants={container}
        initial="hidden"
        animate="show"
        className="space-y-6"
      >
        {activeTab === 'overview' && (
          <>
            {/* Security Stats */}
            <div className="grid grid-cols-4 gap-6">
              <motion.div variants={item}>
                <Card className="p-6 bg-gradient-to-br from-success-500 to-emerald-600 text-white">
                  <div className="flex items-start justify-between">
                    <div>
                      <p className="text-green-100 text-sm font-medium">安全评分</p>
                      <h3 className="text-4xl font-bold mt-2">
                        85<span className="text-xl font-normal opacity-80">/100</span>
                      </h3>
                    </div>
                    <Shield size={32} className="opacity-80" />
                  </div>
                  <Badge className="mt-4 bg-white/20 text-white border-0">状态良好</Badge>
                </Card>
              </motion.div>

              {[
                { label: '安全事件', value: securityAlerts.length, sub: '待处理', icon: AlertTriangle, color: 'text-warning-500' },
                { label: 'MFA 覆盖率', value: '78.5%', sub: '408/520人', icon: Lock, color: 'text-accent-500' },
                { label: '合规状态', value: 'ISO 27001', sub: '已通过', icon: CheckCircle, color: 'text-success-500' },
              ].map((stat, idx) => (
                <motion.div key={idx} variants={item}>
                  <Card className="p-6">
                    <div className="flex items-start justify-between mb-2">
                      <p className="text-sm font-medium text-ink-500">{stat.label}</p>
                      <stat.icon size={20} className={stat.color} />
                    </div>
                    <h3 className="text-2xl font-bold text-ink-900">{stat.value}</h3>
                    <p className="text-xs text-ink-400 mt-1">{stat.sub}</p>
                  </Card>
                </motion.div>
              ))}
            </div>

            {/* Security Alerts */}
            {securityAlerts.length > 0 && (
              <motion.div variants={item}>
                <Card className="overflow-hidden">
                  <div className="px-6 py-4 bg-error-500/5 border-b border-error-500/10 flex items-center gap-2">
                    <AlertCircle size={18} className="text-error-500" />
                    <h3 className="font-semibold text-error-500">待处理安全事件</h3>
                  </div>
                  <div className="divide-y divide-ink-100">
                    {securityAlerts.map((alert) => (
                      <div key={alert.id} className="p-4 flex items-center justify-between hover:bg-ink-50">
                        <div className="flex items-center gap-3">
                          <Badge
                            variant={alert.level === 'high' ? 'danger' : 'warning'}
                            size="sm"
                          >
                            {alert.level === 'high' ? '高危' : '中危'}
                          </Badge>
                          <div>
                            <p className="text-sm font-medium text-ink-900">{alert.title}</p>
                            <p className="text-xs text-ink-500">{alert.description}</p>
                          </div>
                        </div>
                        <div className="flex items-center gap-4">
                          <span className="text-xs text-ink-400">{alert.time}</span>
                          <Button variant="secondary" size="sm">
                            查看详情
                          </Button>
                          {alert.level === 'high' && (
                            <Button variant="danger" size="sm">
                              封禁 IP
                            </Button>
                          )}
                        </div>
                      </div>
                    ))}
                  </div>
                </Card>
              </motion.div>
            )}

            {/* Auth Methods & Map */}
            <div className="grid grid-cols-2 gap-6">
              <motion.div variants={item}>
                <Card>
                  <CardHeader>
                    <CardTitle>认证方式分布</CardTitle>
                  </CardHeader>
                  <CardContent>
                    <div className="space-y-4">
                      {authMethods.map((method) => (
                        <div key={method.name}>
                          <div className="flex justify-between text-sm mb-1.5">
                            <span className="text-ink-600">{method.name}</span>
                            <span className="font-medium text-ink-900">{method.percentage}%</span>
                          </div>
                          <div className="w-full bg-ink-100 rounded-full h-2">
                            <div
                              className={`h-2 rounded-full ${method.color}`}
                              style={{ width: `${method.percentage}%` }}
                            />
                          </div>
                        </div>
                      ))}
                    </div>
                  </CardContent>
                </Card>
              </motion.div>

              <motion.div variants={item}>
                <Card className="h-full flex flex-col items-center justify-center p-8 text-center">
                  <div className="w-16 h-16 rounded-full bg-accent-500/10 flex items-center justify-center mb-4">
                    <Globe size={32} className="text-accent-500" />
                  </div>
                  <h3 className="font-semibold text-ink-900 mb-2">登录来源地图</h3>
                  <p className="text-sm text-ink-500 mb-4">
                    可视化展示当前活跃会话的地理位置分布
                  </p>
                  <Button variant="ghost">查看完整地图</Button>
                </Card>
              </motion.div>
            </div>
          </>
        )}

        {activeTab === 'sso' && (
          <>
            <motion.div variants={item}>
              <Card className="p-6">
                <div className="flex items-center justify-between mb-6">
                  <h3 className="font-semibold text-ink-900">已配置的身份提供商 (IdP)</h3>
                  <Button
                    variant="secondary"
                    icon={<Plus size={16} />}
                    onClick={() => setIsAddSsoModalOpen(true)}
                  >
                    添加 IdP
                  </Button>
                </div>

                <div className="space-y-4">
                  {ssoProviders.map((provider) => (
                    <Card key={provider.id} className="p-4 border border-ink-200">
                      <div className="flex items-center justify-between">
                        <div className="flex items-center gap-4">
                          <div className="w-12 h-12 rounded-lg bg-accent-500/10 flex items-center justify-center text-accent-500 font-bold">
                            {provider.name.substring(0, 2)}
                          </div>
                          <div>
                            <h4 className="font-semibold text-ink-900">{provider.name}</h4>
                            <p className="text-xs text-ink-500">
                              {provider.type} • 关联 {provider.users} 人
                            </p>
                          </div>
                        </div>
                        <div className="flex items-center gap-4">
                          <Badge variant="success" dot>
                            已启用
                          </Badge>
                          <button className="p-2 text-ink-400 hover:text-ink-600 rounded-lg hover:bg-ink-100">
                            <Edit2 size={18} />
                          </button>
                        </div>
                      </div>
                    </Card>
                  ))}

                  <button
                    onClick={() => setIsAddSsoModalOpen(true)}
                    className="w-full py-4 border-2 border-dashed border-ink-200 rounded-xl text-ink-500 hover:border-accent-500 hover:text-accent-500 transition-colors flex items-center justify-center gap-2"
                  >
                    <Plus size={18} />
                    <span>添加身份提供商</span>
                  </button>
                </div>
              </Card>
            </motion.div>

            <motion.div variants={item}>
              <Card className="p-6">
                <h3 className="font-semibold text-ink-900 mb-4">全局 SSO 策略</h3>
                <div className="space-y-1 divide-y divide-ink-100">
                  <LabeledToggle
                    label="强制 SSO 登录"
                    description="启用后，非管理员用户只能通过 SSO 登录"
                    checked={true}
                    onChange={() => {}}
                  />
                  <LabeledToggle
                    label="自动创建用户 (JIT)"
                    description="首次 SSO 登录时自动创建账户"
                    checked={true}
                    onChange={() => {}}
                  />
                  <LabeledToggle
                    label="自动同步用户属性"
                    description="每次登录时从 IdP 同步用户信息"
                    checked={false}
                    onChange={() => {}}
                  />
                </div>
              </Card>
            </motion.div>
          </>
        )}

        {activeTab === 'audit' && (
          <motion.div variants={item}>
            <Card className="overflow-hidden">
              <div className="px-6 py-4 border-b border-ink-100 flex items-center justify-between bg-ink-50">
                <h3 className="font-semibold text-ink-900">系统审计日志</h3>
                <div className="flex items-center gap-2">
                  <select className="px-3 py-1.5 border border-ink-300 rounded-lg text-sm bg-white">
                    <option>最近 7 天</option>
                    <option>最近 30 天</option>
                    <option>最近 90 天</option>
                  </select>
                  <Button variant="secondary" size="sm" icon={<Download size={14} />}>
                    导出
                  </Button>
                </div>
              </div>

              <Table>
                <TableHeader>
                  <TableRow hover={false}>
                    <TableHead>时间</TableHead>
                    <TableHead>用户</TableHead>
                    <TableHead>操作</TableHead>
                    <TableHead>资源</TableHead>
                    <TableHead>IP 地址</TableHead>
                    <TableHead>结果</TableHead>
                  </TableRow>
                </TableHeader>
                <TableBody>
                  {auditLogs.map((log) => (
                    <TableRow key={log.id}>
                      <TableCell className="font-mono text-xs text-ink-500">
                        {log.time}
                      </TableCell>
                      <TableCell className="font-medium text-ink-900">{log.user}</TableCell>
                      <TableCell>{log.action}</TableCell>
                      <TableCell className="font-mono text-xs text-ink-600">
                        {log.resource}
                      </TableCell>
                      <TableCell className="font-mono text-xs text-ink-500">{log.ip}</TableCell>
                      <TableCell>
                        {log.result === 'success' ? (
                          <Badge variant="success" size="sm">
                            成功
                          </Badge>
                        ) : (
                          <Badge variant="danger" size="sm">
                            失败
                          </Badge>
                        )}
                      </TableCell>
                    </TableRow>
                  ))}
                </TableBody>
              </Table>
            </Card>
          </motion.div>
        )}

        {activeTab === 'alerts' && (
          <>
            <motion.div variants={item}>
              <Card className="overflow-hidden">
                <div className="px-6 py-4 border-b border-ink-100 flex items-center justify-between bg-ink-50">
                  <h3 className="font-semibold text-ink-900">告警规则</h3>
                  <Button icon={<Plus size={16} />} onClick={() => setIsAddRuleModalOpen(true)}>
                    创建规则
                  </Button>
                </div>

                <Table>
                  <TableHeader>
                    <TableRow hover={false}>
                      <TableHead>规则名称</TableHead>
                      <TableHead>触发条件</TableHead>
                      <TableHead>动作</TableHead>
                      <TableHead>状态</TableHead>
                      <TableHead align="right">操作</TableHead>
                    </TableRow>
                  </TableHeader>
                  <TableBody>
                    {alertRules.map((rule) => (
                      <TableRow key={rule.id}>
                        <TableCell className="font-medium text-ink-900">{rule.name}</TableCell>
                        <TableCell className="text-ink-600 max-w-xs truncate">
                          {rule.condition}
                        </TableCell>
                        <TableCell className="text-ink-600">{rule.action}</TableCell>
                        <TableCell>
                          <Toggle
                            checked={rule.enabled}
                            onChange={() => toggleRuleEnabled(rule.id)}
                            size="sm"
                          />
                        </TableCell>
                        <TableCell align="right">
                          <div className="flex items-center justify-end gap-1">
                            <button className="p-2 text-ink-400 hover:text-accent-500 hover:bg-accent-500/5 rounded-lg">
                              <Edit2 size={16} />
                            </button>
                            <button
                              onClick={() => deleteRule(rule.id)}
                              className="p-2 text-ink-400 hover:text-error-500 hover:bg-error-500/5 rounded-lg"
                            >
                              <Trash2 size={16} />
                            </button>
                          </div>
                        </TableCell>
                      </TableRow>
                    ))}
                  </TableBody>
                </Table>
              </Card>
            </motion.div>

            <motion.div variants={item}>
              <Card className="p-4 bg-accent-500/5 border-accent-500/20">
                <div className="flex items-start gap-3">
                  <AlertCircle size={20} className="text-accent-500 shrink-0 mt-0.5" />
                  <div>
                    <h4 className="font-medium text-ink-900 mb-1">告警规则说明</h4>
                    <p className="text-sm text-ink-600">
                      告警规则用于自动检测和响应安全事件。当触发条件满足时，系统将执行配置的动作。
                      您可以创建自定义规则来满足特定的安全需求。
                    </p>
                  </div>
                </div>
              </Card>
            </motion.div>
          </>
        )}
      </motion.div>

      {/* Add Alert Rule Modal */}
      <Modal
        isOpen={isAddRuleModalOpen}
        onClose={() => setIsAddRuleModalOpen(false)}
        title="创建告警规则"
        description="配置自动化安全告警规则"
        size="lg"
      >
        <div className="space-y-6">
          <Input
            label="规则名称"
            placeholder="例如: 暴力破解检测"
            value={newRule.name}
            onChange={(e) => setNewRule({ ...newRule, name: e.target.value })}
          />

          <Textarea
            label="触发条件"
            placeholder="例如: 同一 IP 5分钟内登录失败 > 10 次"
            value={newRule.condition}
            onChange={(e) => setNewRule({ ...newRule, condition: e.target.value })}
            rows={3}
          />

          <Select
            label="响应动作"
            value={newRule.action}
            onChange={(e) => setNewRule({ ...newRule, action: e.target.value })}
            options={[
              { value: '', label: '请选择动作' },
              { value: '封禁 IP 30 分钟', label: '封禁 IP 30 分钟' },
              { value: '封禁 IP 1 小时', label: '封禁 IP 1 小时' },
              { value: '要求 MFA', label: '要求 MFA 验证' },
              { value: '通知管理员', label: '通知管理员' },
              { value: '锁定账户', label: '锁定账户' },
            ]}
          />

          <LabeledToggle
            label="立即启用"
            description="规则创建后立即生效"
            checked={newRule.enabled}
            onChange={(checked) => setNewRule({ ...newRule, enabled: checked })}
          />
        </div>

        <ModalFooter>
          <Button variant="secondary" onClick={() => setIsAddRuleModalOpen(false)}>
            取消
          </Button>
          <Button
            onClick={handleAddRule}
            disabled={!newRule.name || !newRule.condition || !newRule.action}
          >
            创建规则
          </Button>
        </ModalFooter>
      </Modal>

      {/* Add SSO Modal */}
      <Modal
        isOpen={isAddSsoModalOpen}
        onClose={() => setIsAddSsoModalOpen(false)}
        title="添加身份提供商"
        description="配置企业 SSO 集成"
        size="md"
      >
        <div className="space-y-6">
          <Input label="名称" placeholder="例如: 企业微信 SSO" />

          <Select
            label="协议类型"
            options={[
              { value: 'oidc', label: 'OpenID Connect (OIDC)' },
              { value: 'saml', label: 'SAML 2.0' },
              { value: 'oauth', label: 'OAuth 2.0' },
            ]}
          />

          <Input label="Client ID" placeholder="your-client-id" />
          <Input label="Client Secret" type="password" placeholder="your-client-secret" />
          <Input
            label="Authorization Endpoint"
            placeholder="https://login.example.com/oauth/authorize"
          />
        </div>

        <ModalFooter>
          <Button variant="secondary" onClick={() => setIsAddSsoModalOpen(false)}>
            取消
          </Button>
          <Button>添加 IdP</Button>
        </ModalFooter>
      </Modal>
    </div>
  )
}
