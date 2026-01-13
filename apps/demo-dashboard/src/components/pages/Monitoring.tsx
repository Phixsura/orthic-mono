import { useState } from 'react'
import { motion } from 'framer-motion'
import {
  LayoutDashboard,
  Bell,
  Plus,
  Trash2,
  Edit3,
  Save,
  TrendingUp,
  TrendingDown,
  Activity,
  Building2,
  Users,
  Crown,
} from 'lucide-react'
import {
  AreaChart,
  Area,
  BarChart,
  Bar,
  LineChart,
  Line,
  PieChart,
  Pie,
  Cell,
  XAxis,
  YAxis,
  CartesianGrid,
  Tooltip,
  ResponsiveContainer,
  Legend,
} from 'recharts'
import { Card, CardHeader, CardTitle, CardContent } from '@/components/ui/Card'
import { Button } from '@/components/ui/Button'
import { Badge } from '@/components/ui/Badge'
import { Input, Select } from '@/components/ui/Input'
import { Tabs } from '@/components/ui/Tabs'
import { Toggle } from '@/components/ui/Toggle'
import { Modal, ModalHeader, ModalBody, ModalFooter } from '@/components/ui/Modal'
import { PageHeader } from '@/components/layout/PageHeader'
import { useUser, useRoleAccess } from '@/contexts/UserContext'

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

interface Widget {
  id: string
  type: 'line' | 'area' | 'bar' | 'pie' | 'stat'
  title: string
  metric: string
  size: 'sm' | 'md' | 'lg'
}

interface AlertRule {
  id: string
  name: string
  metric: string
  condition: 'gt' | 'lt' | 'eq'
  threshold: number
  duration: number
  severity: 'critical' | 'warning' | 'info'
  channels: string[]
  enabled: boolean
  lastTriggered?: string
}

const COLORS = ['#007AFF', '#34C759', '#FF9500', '#FF3B30', '#AF52DE', '#5856D6']

// Generate different data based on scope
const generateData = (scope: 'company' | 'department' | 'personal', deptName?: string) => {
  const multiplier = scope === 'company' ? 1 : scope === 'department' ? 0.3 : 0.05

  return {
    timeSeriesData: Array.from({ length: 24 }, (_, i) => ({
      time: `${String(i).padStart(2, '0')}:00`,
      requests: Math.floor((Math.random() * 5000 + 1000) * multiplier),
      tokens: Math.floor((Math.random() * 500000 + 100000) * multiplier),
      latency: Math.floor(Math.random() * 300) + 100,
      errors: Math.floor(Math.random() * 50 * multiplier),
      cost: (Math.random() * 100 + 20) * multiplier,
    })),
    pieData: scope === 'company'
      ? [
          { name: '研发中心', value: 45 },
          { name: 'AI实验室', value: 30 },
          { name: '数据部门', value: 15 },
          { name: '其他', value: 10 },
        ]
      : scope === 'department'
      ? [
          { name: 'GPT-4o', value: 40 },
          { name: 'Claude 3.5', value: 35 },
          { name: 'DeepSeek', value: 25 },
        ]
      : [
          { name: '代码生成', value: 50 },
          { name: '文档写作', value: 30 },
          { name: '问答', value: 20 },
        ],
    stats: {
      requests: {
        value: scope === 'company' ? '128.5K' : scope === 'department' ? '38.6K' : '2.1K',
        trend: 12.5
      },
      tokens: {
        value: scope === 'company' ? '45.2M' : scope === 'department' ? '13.6M' : '892K',
        trend: 8.3
      },
      latency: { value: '186', trend: -5.2 },
      errors: {
        value: scope === 'company' ? '0.12' : scope === 'department' ? '0.08' : '0.02',
        trend: -15.8
      },
    },
    deptData: scope === 'company'
      ? [
          { name: '研发中心', value: 45000 },
          { name: 'AI实验室', value: 28000 },
          { name: '数据部门', value: 15000 },
          { name: '产品部', value: 8000 },
        ]
      : [
          { name: '后端组', value: 15000 },
          { name: '前端组', value: 12000 },
          { name: 'AI组', value: 8000 },
          { name: '测试组', value: 3000 },
        ],
  }
}

// Default widgets for different roles
const getDefaultWidgets = (role: 'executive' | 'manager' | 'employee'): Widget[] => {
  const base: Widget[] = [
    { id: '1', type: 'stat', title: '总请求量', metric: 'requests', size: 'sm' },
    { id: '2', type: 'stat', title: '总 Token', metric: 'tokens', size: 'sm' },
    { id: '3', type: 'stat', title: '平均延迟', metric: 'latency', size: 'sm' },
    { id: '4', type: 'stat', title: '错误率', metric: 'errors', size: 'sm' },
    { id: '5', type: 'area', title: '请求趋势', metric: 'requests', size: 'lg' },
  ]

  if (role === 'executive') {
    return [
      ...base,
      { id: '6', type: 'pie', title: '部门分布', metric: 'departments', size: 'md' },
      { id: '7', type: 'bar', title: '部门用量排名', metric: 'departments', size: 'md' },
      { id: '8', type: 'line', title: '成本趋势', metric: 'cost', size: 'md' },
    ]
  } else if (role === 'manager') {
    return [
      ...base,
      { id: '6', type: 'pie', title: '模型使用分布', metric: 'models', size: 'md' },
      { id: '7', type: 'bar', title: '团队用量', metric: 'team', size: 'md' },
    ]
  } else {
    return [
      ...base,
      { id: '6', type: 'pie', title: '使用场景', metric: 'usage', size: 'md' },
    ]
  }
}

const metrics = [
  { value: 'error_rate', label: '错误率 (%)' },
  { value: 'latency_p99', label: 'P99 延迟 (ms)' },
  { value: 'latency_avg', label: '平均延迟 (ms)' },
  { value: 'requests_per_min', label: 'RPM (请求/分)' },
  { value: 'tokens_per_min', label: 'TPM (Token/分)' },
  { value: 'quota_usage', label: '配额使用率 (%)' },
  { value: 'daily_cost', label: '日成本 ($)' },
]

export function Monitoring() {
  const { user } = useUser()
  const { isExecutive, isManager, canViewAllData } = useRoleAccess()
  const userRole = user?.role || 'employee'

  const [activeTab, setActiveTab] = useState('dashboard')
  const [isEditMode, setIsEditMode] = useState(false)
  const [showAddWidget, setShowAddWidget] = useState(false)
  const [showAddAlert, setShowAddAlert] = useState(false)
  const [selectedTimeRange, setSelectedTimeRange] = useState('24h')
  const [editingAlert, setEditingAlert] = useState<AlertRule | null>(null)

  // Determine data scope based on role
  const dataScope = isExecutive ? 'company' : isManager ? 'department' : 'personal'
  const scopeLabel = isExecutive ? '全公司' : isManager ? user?.dept || '部门' : '个人'
  const data = generateData(dataScope, user?.dept)

  const tabs = [
    { id: 'dashboard', label: '仪表盘', icon: <LayoutDashboard size={16} /> },
    { id: 'alerts', label: '告警规则', icon: <Bell size={16} /> },
  ]

  const [widgets, setWidgets] = useState<Widget[]>(getDefaultWidgets(userRole))

  const [alertRules, setAlertRules] = useState<AlertRule[]>([
    {
      id: '1',
      name: '高错误率告警',
      metric: 'error_rate',
      condition: 'gt',
      threshold: 5,
      duration: 5,
      severity: 'critical',
      channels: ['email', 'wecom'],
      enabled: true,
      lastTriggered: '2024-01-20 14:30',
    },
    {
      id: '2',
      name: '延迟过高告警',
      metric: 'latency_p99',
      condition: 'gt',
      threshold: 3000,
      duration: 10,
      severity: 'warning',
      channels: ['email'],
      enabled: true,
    },
    {
      id: '3',
      name: '配额即将用尽',
      metric: 'quota_usage',
      condition: 'gt',
      threshold: 90,
      duration: 0,
      severity: 'warning',
      channels: ['email', 'wecom'],
      enabled: true,
      lastTriggered: '2024-01-19 09:15',
    },
  ])

  const [newAlert, setNewAlert] = useState<Partial<AlertRule>>({
    name: '',
    metric: 'error_rate',
    condition: 'gt',
    threshold: 0,
    duration: 5,
    severity: 'warning',
    channels: ['email'],
    enabled: true,
  })

  const timeRanges = [
    { value: '1h', label: '1 小时' },
    { value: '6h', label: '6 小时' },
    { value: '24h', label: '24 小时' },
    { value: '7d', label: '7 天' },
    { value: '30d', label: '30 天' },
  ]

  const widgetTypes = [
    { value: 'stat', label: '统计卡片' },
    { value: 'line', label: '折线图' },
    { value: 'area', label: '面积图' },
    { value: 'bar', label: '柱状图' },
    { value: 'pie', label: '饼图' },
  ]

  const deleteWidget = (id: string) => {
    setWidgets(widgets.filter((w) => w.id !== id))
  }

  const addWidget = (type: Widget['type']) => {
    const newWidget: Widget = {
      id: Date.now().toString(),
      type,
      title: `新建${widgetTypes.find((t) => t.value === type)?.label || '图表'}`,
      metric: 'requests',
      size: type === 'stat' ? 'sm' : 'md',
    }
    setWidgets([...widgets, newWidget])
    setShowAddWidget(false)
  }

  const toggleAlertRule = (id: string) => {
    setAlertRules(
      alertRules.map((rule) => (rule.id === id ? { ...rule, enabled: !rule.enabled } : rule))
    )
  }

  const deleteAlertRule = (id: string) => {
    setAlertRules(alertRules.filter((rule) => rule.id !== id))
  }

  const saveAlert = () => {
    if (editingAlert) {
      setAlertRules(
        alertRules.map((rule) =>
          rule.id === editingAlert.id ? { ...editingAlert } : rule
        )
      )
    } else if (newAlert.name && newAlert.metric) {
      setAlertRules([
        ...alertRules,
        { ...newAlert, id: Date.now().toString() } as AlertRule,
      ])
    }
    setShowAddAlert(false)
    setEditingAlert(null)
    setNewAlert({
      name: '',
      metric: 'error_rate',
      condition: 'gt',
      threshold: 0,
      duration: 5,
      severity: 'warning',
      channels: ['email'],
      enabled: true,
    })
  }

  const renderWidget = (widget: Widget) => {
    switch (widget.type) {
      case 'stat':
        const stat = data.stats[widget.metric as keyof typeof data.stats] || { value: '0', trend: 0 }
        const units: Record<string, string> = { requests: '次', tokens: '', latency: 'ms', errors: '%' }
        return (
          <Card className="p-4 h-full relative group">
            {isEditMode && (
              <div className="absolute top-2 right-2 flex gap-1 opacity-0 group-hover:opacity-100 transition-opacity">
                <Button variant="ghost" size="sm" icon={<Trash2 size={14} />} onClick={() => deleteWidget(widget.id)} className="text-error-500" />
              </div>
            )}
            <p className="text-sm text-ink-500 mb-1">{widget.title}</p>
            <div className="flex items-baseline gap-2">
              <span className="text-2xl font-semibold text-ink-900">
                {stat.value}
              </span>
              <span className="text-sm text-ink-500">{units[widget.metric] || ''}</span>
            </div>
            <div
              className={`flex items-center gap-1 mt-1 text-sm ${
                stat.trend >= 0 ? 'text-success-500' : 'text-error-500'
              }`}
            >
              {stat.trend >= 0 ? <TrendingUp size={14} /> : <TrendingDown size={14} />}
              {Math.abs(stat.trend)}%
            </div>
          </Card>
        )

      case 'area':
        return (
          <Card className="p-4 h-full relative group">
            {isEditMode && (
              <div className="absolute top-2 right-2 z-10 flex gap-1 opacity-0 group-hover:opacity-100 transition-opacity">
                <Button variant="ghost" size="sm" icon={<Trash2 size={14} />} onClick={() => deleteWidget(widget.id)} className="text-error-500" />
              </div>
            )}
            <p className="text-sm font-medium text-ink-900 mb-4">{widget.title}</p>
            <ResponsiveContainer width="100%" height={200}>
              <AreaChart data={data.timeSeriesData}>
                <defs>
                  <linearGradient id="colorRequests" x1="0" y1="0" x2="0" y2="1">
                    <stop offset="5%" stopColor="#007AFF" stopOpacity={0.2} />
                    <stop offset="95%" stopColor="#007AFF" stopOpacity={0} />
                  </linearGradient>
                </defs>
                <CartesianGrid strokeDasharray="3 3" stroke="#E5E5EA" />
                <XAxis dataKey="time" stroke="#8E8E93" fontSize={12} />
                <YAxis stroke="#8E8E93" fontSize={12} />
                <Tooltip
                  contentStyle={{
                    background: 'white',
                    border: 'none',
                    borderRadius: '12px',
                    boxShadow: '0 4px 12px rgba(0,0,0,0.1)',
                  }}
                />
                <Area
                  type="monotone"
                  dataKey="requests"
                  stroke="#007AFF"
                  fill="url(#colorRequests)"
                  strokeWidth={2}
                />
              </AreaChart>
            </ResponsiveContainer>
          </Card>
        )

      case 'line':
        return (
          <Card className="p-4 h-full relative group">
            {isEditMode && (
              <div className="absolute top-2 right-2 z-10 flex gap-1 opacity-0 group-hover:opacity-100 transition-opacity">
                <Button variant="ghost" size="sm" icon={<Trash2 size={14} />} onClick={() => deleteWidget(widget.id)} className="text-error-500" />
              </div>
            )}
            <p className="text-sm font-medium text-ink-900 mb-4">{widget.title}</p>
            <ResponsiveContainer width="100%" height={200}>
              <LineChart data={data.timeSeriesData}>
                <CartesianGrid strokeDasharray="3 3" stroke="#E5E5EA" />
                <XAxis dataKey="time" stroke="#8E8E93" fontSize={12} />
                <YAxis stroke="#8E8E93" fontSize={12} />
                <Tooltip
                  contentStyle={{
                    background: 'white',
                    border: 'none',
                    borderRadius: '12px',
                    boxShadow: '0 4px 12px rgba(0,0,0,0.1)',
                  }}
                />
                <Line
                  type="monotone"
                  dataKey={widget.metric === 'cost' ? 'cost' : 'latency'}
                  stroke="#FF9500"
                  strokeWidth={2}
                  dot={false}
                />
              </LineChart>
            </ResponsiveContainer>
          </Card>
        )

      case 'bar':
        return (
          <Card className="p-4 h-full relative group">
            {isEditMode && (
              <div className="absolute top-2 right-2 z-10 flex gap-1 opacity-0 group-hover:opacity-100 transition-opacity">
                <Button variant="ghost" size="sm" icon={<Trash2 size={14} />} onClick={() => deleteWidget(widget.id)} className="text-error-500" />
              </div>
            )}
            <p className="text-sm font-medium text-ink-900 mb-4">{widget.title}</p>
            <ResponsiveContainer width="100%" height={200}>
              <BarChart data={data.deptData} layout="vertical">
                <CartesianGrid strokeDasharray="3 3" stroke="#E5E5EA" horizontal={false} />
                <XAxis type="number" stroke="#8E8E93" fontSize={12} />
                <YAxis dataKey="name" type="category" stroke="#8E8E93" fontSize={12} width={60} />
                <Tooltip
                  contentStyle={{
                    background: 'white',
                    border: 'none',
                    borderRadius: '12px',
                    boxShadow: '0 4px 12px rgba(0,0,0,0.1)',
                  }}
                />
                <Bar dataKey="value" fill="#007AFF" radius={[0, 4, 4, 0]} />
              </BarChart>
            </ResponsiveContainer>
          </Card>
        )

      case 'pie':
        return (
          <Card className="p-4 h-full relative group">
            {isEditMode && (
              <div className="absolute top-2 right-2 z-10 flex gap-1 opacity-0 group-hover:opacity-100 transition-opacity">
                <Button variant="ghost" size="sm" icon={<Trash2 size={14} />} onClick={() => deleteWidget(widget.id)} className="text-error-500" />
              </div>
            )}
            <p className="text-sm font-medium text-ink-900 mb-4">{widget.title}</p>
            <ResponsiveContainer width="100%" height={200}>
              <PieChart>
                <Pie
                  data={data.pieData}
                  cx="50%"
                  cy="50%"
                  innerRadius={50}
                  outerRadius={70}
                  paddingAngle={2}
                  dataKey="value"
                >
                  {data.pieData.map((_, index) => (
                    <Cell key={`cell-${index}`} fill={COLORS[index % COLORS.length]} />
                  ))}
                </Pie>
                <Tooltip
                  contentStyle={{
                    background: 'white',
                    border: 'none',
                    borderRadius: '12px',
                    boxShadow: '0 4px 12px rgba(0,0,0,0.1)',
                  }}
                />
                <Legend />
              </PieChart>
            </ResponsiveContainer>
          </Card>
        )

      default:
        return <Card className="p-4 h-full">{widget.title}</Card>
    }
  }

  return (
    <div>
      <PageHeader
        title="监控中心"
        description={
          <div className="flex items-center gap-2">
            <span>实时监控平台运行状态和性能指标</span>
            <Badge
              variant={isExecutive ? 'warning' : isManager ? 'info' : 'success'}
              size="sm"
            >
              {isExecutive && <Crown size={12} className="mr-1" />}
              {isManager && !isExecutive && <Building2 size={12} className="mr-1" />}
              {!isManager && <Users size={12} className="mr-1" />}
              {scopeLabel}数据
            </Badge>
          </div>
        }
        action={
          activeTab === 'dashboard' ? (
            <div className="flex items-center gap-3">
              <Select
                value={selectedTimeRange}
                onChange={(e) => setSelectedTimeRange(e.target.value)}
                options={timeRanges}
                className="w-32"
              />
              {isEditMode ? (
                <>
                  <Button
                    variant="secondary"
                    icon={<Plus size={16} />}
                    onClick={() => setShowAddWidget(true)}
                  >
                    添加组件
                  </Button>
                  <Button icon={<Save size={16} />} onClick={() => setIsEditMode(false)}>
                    保存布局
                  </Button>
                </>
              ) : (
                <Button
                  variant="secondary"
                  icon={<Edit3 size={16} />}
                  onClick={() => setIsEditMode(true)}
                >
                  编辑仪表盘
                </Button>
              )}
            </div>
          ) : (
            <Button icon={<Plus size={16} />} onClick={() => setShowAddAlert(true)}>
              添加告警规则
            </Button>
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
        {activeTab === 'dashboard' && (
          <>
            {/* Scope indicator for non-executives */}
            {!isExecutive && (
              <motion.div variants={item}>
                <Card className="p-4 bg-accent-500/5 border-accent-500/20">
                  <div className="flex items-center gap-3">
                    {isManager ? (
                      <Building2 size={20} className="text-accent-500" />
                    ) : (
                      <Users size={20} className="text-success-500" />
                    )}
                    <div>
                      <p className="font-medium text-ink-900">
                        {isManager ? `${user?.dept} 数据视图` : '个人使用数据'}
                      </p>
                      <p className="text-sm text-ink-500">
                        {isManager
                          ? '您正在查看您负责的部门数据，可以添加自定义看板'
                          : '您正在查看个人使用数据，可以添加自定义看板追踪使用情况'
                        }
                      </p>
                    </div>
                  </div>
                </Card>
              </motion.div>
            )}

            {/* Stat Cards Row */}
            <motion.div variants={item} className="grid grid-cols-4 gap-4">
              {widgets
                .filter((w) => w.type === 'stat')
                .map((widget) => (
                  <div key={widget.id}>{renderWidget(widget)}</div>
                ))}
            </motion.div>

            {/* Charts Grid */}
            <motion.div variants={item} className="grid grid-cols-4 gap-4">
              {widgets
                .filter((w) => w.type !== 'stat')
                .map((widget) => (
                  <div
                    key={widget.id}
                    className={
                      widget.size === 'lg' ? 'col-span-2' : widget.size === 'sm' ? 'col-span-1' : 'col-span-2'
                    }
                  >
                    {renderWidget(widget)}
                  </div>
                ))}
            </motion.div>

            {isEditMode && widgets.filter((w) => w.type !== 'stat').length === 0 && (
              <motion.div variants={item}>
                <Card
                  className="p-8 border-dashed border-2 border-ink-200 flex flex-col items-center justify-center cursor-pointer hover:border-accent-500 hover:bg-accent-500/5 transition-colors"
                  onClick={() => setShowAddWidget(true)}
                >
                  <Plus size={32} className="text-ink-400 mb-2" />
                  <p className="text-ink-500">点击添加图表组件</p>
                </Card>
              </motion.div>
            )}
          </>
        )}

        {activeTab === 'alerts' && (
          <>
            <motion.div variants={item}>
              <Card>
                <div className="divide-y divide-ink-100">
                  {alertRules.map((rule) => (
                    <div
                      key={rule.id}
                      className="p-4 flex items-center justify-between hover:bg-ink-50"
                    >
                      <div className="flex items-center gap-4">
                        <div
                          className={`w-3 h-3 rounded-full ${
                            rule.enabled
                              ? rule.severity === 'critical'
                                ? 'bg-error-500'
                                : rule.severity === 'warning'
                                ? 'bg-warning-500'
                                : 'bg-accent-500'
                              : 'bg-ink-300'
                          }`}
                        />
                        <div>
                          <div className="flex items-center gap-2">
                            <p className="font-medium text-ink-900">{rule.name}</p>
                            <Badge
                              variant={
                                rule.severity === 'critical'
                                  ? 'danger'
                                  : rule.severity === 'warning'
                                  ? 'warning'
                                  : 'info'
                              }
                              size="sm"
                            >
                              {rule.severity === 'critical'
                                ? '严重'
                                : rule.severity === 'warning'
                                ? '警告'
                                : '提示'}
                            </Badge>
                            {!rule.enabled && (
                              <Badge variant="secondary" size="sm">
                                已禁用
                              </Badge>
                            )}
                          </div>
                          <p className="text-sm text-ink-500 mt-0.5">
                            {metrics.find((m) => m.value === rule.metric)?.label}{' '}
                            {rule.condition === 'gt' ? '>' : rule.condition === 'lt' ? '<' : '='}{' '}
                            {rule.threshold}
                            {rule.duration > 0 && ` 持续 ${rule.duration} 分钟`}
                          </p>
                        </div>
                      </div>
                      <div className="flex items-center gap-4">
                        <div className="flex items-center gap-2 text-sm text-ink-500">
                          {rule.channels.map((channel) => (
                            <Badge key={channel} variant="secondary" size="sm">
                              {channel === 'email' ? '邮件' : channel === 'wecom' ? '企微' : channel}
                            </Badge>
                          ))}
                        </div>
                        {rule.lastTriggered && (
                          <span className="text-xs text-ink-400">
                            上次触发: {rule.lastTriggered}
                          </span>
                        )}
                        <div className="flex items-center gap-2">
                          <Toggle
                            checked={rule.enabled}
                            onChange={() => toggleAlertRule(rule.id)}
                            size="sm"
                          />
                          <Button
                            variant="ghost"
                            size="sm"
                            icon={<Edit3 size={14} />}
                            onClick={() => {
                              setEditingAlert(rule)
                              setShowAddAlert(true)
                            }}
                          />
                          <Button
                            variant="ghost"
                            size="sm"
                            icon={<Trash2 size={14} />}
                            onClick={() => deleteAlertRule(rule.id)}
                            className="text-error-500"
                          />
                        </div>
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
                    <Bell size={18} className="text-accent-500" />
                  </div>
                  <div>
                    <h4 className="font-medium text-ink-900 mb-1">告警规则说明</h4>
                    <ul className="text-sm text-ink-600 space-y-1">
                      <li>• <strong>严重 (Critical)</strong>: 立即通知，需要紧急处理的问题</li>
                      <li>• <strong>警告 (Warning)</strong>: 需要关注但不紧急的问题</li>
                      <li>• <strong>提示 (Info)</strong>: 信息性通知，便于跟踪</li>
                      <li>• 持续时间设为 0 表示立即触发，无需持续观察</li>
                    </ul>
                  </div>
                </div>
              </Card>
            </motion.div>
          </>
        )}
      </motion.div>

      {/* Add Widget Modal */}
      <Modal isOpen={showAddWidget} onClose={() => setShowAddWidget(false)} size="sm">
        <ModalHeader onClose={() => setShowAddWidget(false)}>添加监控组件</ModalHeader>
        <ModalBody>
          <div className="grid grid-cols-2 gap-3">
            {widgetTypes.map((type) => (
              <Card
                key={type.value}
                className="p-4 cursor-pointer hover:border-accent-500 hover:bg-accent-500/5 transition-colors text-center"
                onClick={() => addWidget(type.value as Widget['type'])}
              >
                <div className="w-12 h-12 mx-auto mb-2 rounded-lg bg-ink-100 flex items-center justify-center">
                  <Activity size={24} className="text-ink-600" />
                </div>
                <p className="font-medium text-ink-900">{type.label}</p>
              </Card>
            ))}
          </div>
        </ModalBody>
      </Modal>

      {/* Add/Edit Alert Modal */}
      <Modal isOpen={showAddAlert} onClose={() => { setShowAddAlert(false); setEditingAlert(null); }} size="md">
        <ModalHeader onClose={() => { setShowAddAlert(false); setEditingAlert(null); }}>
          {editingAlert ? '编辑告警规则' : '添加告警规则'}
        </ModalHeader>
        <ModalBody>
          <div className="space-y-4">
            <Input
              label="规则名称"
              value={editingAlert?.name || newAlert.name || ''}
              onChange={(e) =>
                editingAlert
                  ? setEditingAlert({ ...editingAlert, name: e.target.value })
                  : setNewAlert({ ...newAlert, name: e.target.value })
              }
              placeholder="例如: 高错误率告警"
            />

            <div className="grid grid-cols-3 gap-4">
              <Select
                label="监控指标"
                value={editingAlert?.metric || newAlert.metric || 'error_rate'}
                onChange={(e) =>
                  editingAlert
                    ? setEditingAlert({ ...editingAlert, metric: e.target.value })
                    : setNewAlert({ ...newAlert, metric: e.target.value })
                }
                options={metrics}
              />
              <Select
                label="条件"
                value={editingAlert?.condition || newAlert.condition || 'gt'}
                onChange={(e) =>
                  editingAlert
                    ? setEditingAlert({ ...editingAlert, condition: e.target.value as 'gt' | 'lt' | 'eq' })
                    : setNewAlert({ ...newAlert, condition: e.target.value as 'gt' | 'lt' | 'eq' })
                }
                options={[
                  { value: 'gt', label: '大于' },
                  { value: 'lt', label: '小于' },
                  { value: 'eq', label: '等于' },
                ]}
              />
              <Input
                label="阈值"
                type="number"
                value={editingAlert?.threshold || newAlert.threshold || 0}
                onChange={(e) =>
                  editingAlert
                    ? setEditingAlert({ ...editingAlert, threshold: parseFloat(e.target.value) })
                    : setNewAlert({ ...newAlert, threshold: parseFloat(e.target.value) })
                }
              />
            </div>

            <div className="grid grid-cols-2 gap-4">
              <Input
                label="持续时间 (分钟)"
                type="number"
                value={editingAlert?.duration || newAlert.duration || 0}
                onChange={(e) =>
                  editingAlert
                    ? setEditingAlert({ ...editingAlert, duration: parseInt(e.target.value) })
                    : setNewAlert({ ...newAlert, duration: parseInt(e.target.value) })
                }
                hint="0 表示立即触发"
              />
              <Select
                label="严重程度"
                value={editingAlert?.severity || newAlert.severity || 'warning'}
                onChange={(e) =>
                  editingAlert
                    ? setEditingAlert({ ...editingAlert, severity: e.target.value as 'critical' | 'warning' | 'info' })
                    : setNewAlert({ ...newAlert, severity: e.target.value as 'critical' | 'warning' | 'info' })
                }
                options={[
                  { value: 'critical', label: '严重' },
                  { value: 'warning', label: '警告' },
                  { value: 'info', label: '提示' },
                ]}
              />
            </div>

            <div>
              <label className="block text-sm font-medium text-ink-700 mb-2">通知渠道</label>
              <div className="flex gap-4">
                {['email', 'wecom', 'slack'].map((channel) => (
                  <label key={channel} className="flex items-center gap-2 cursor-pointer">
                    <input
                      type="checkbox"
                      checked={(editingAlert?.channels || newAlert.channels || []).includes(channel)}
                      onChange={(e) => {
                        const channels = editingAlert?.channels || newAlert.channels || []
                        const newChannels = e.target.checked
                          ? [...channels, channel]
                          : channels.filter((c) => c !== channel)
                        editingAlert
                          ? setEditingAlert({ ...editingAlert, channels: newChannels })
                          : setNewAlert({ ...newAlert, channels: newChannels })
                      }}
                      className="rounded text-accent-500 focus:ring-accent-500"
                    />
                    <span className="text-sm text-ink-700">
                      {channel === 'email' ? '邮件' : channel === 'wecom' ? '企业微信' : 'Slack'}
                    </span>
                  </label>
                ))}
              </div>
            </div>
          </div>
        </ModalBody>
        <ModalFooter>
          <Button variant="secondary" onClick={() => { setShowAddAlert(false); setEditingAlert(null); }}>
            取消
          </Button>
          <Button onClick={saveAlert}>
            {editingAlert ? '保存' : '添加'}
          </Button>
        </ModalFooter>
      </Modal>
    </div>
  )
}
