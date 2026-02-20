import React, { useState } from 'react'
import { motion } from 'framer-motion'
import {
  Download,
  AlertTriangle,
  AlertCircle,
  TrendingDown,
  Building2,
  User,
  Crown,
  Briefcase,
  Zap,
  BarChart3,
  EyeOff,
} from 'lucide-react'
import {
  PieChart,
  Pie,
  Cell,
  ResponsiveContainer,
  Tooltip,
  Legend,
  BarChart,
  Bar,
  XAxis,
  YAxis,
  CartesianGrid,
  LineChart,
  Line,
  Area,
  AreaChart,
} from 'recharts'
import { Card, CardHeader, CardTitle, CardContent, StatCard } from '@/components/ui/Card'
import { Button } from '@/components/ui/Button'
import { Badge } from '@/components/ui/Badge'
import { Progress, CircularProgress } from '@/components/ui/Progress'
import { Tabs } from '@/components/ui/Tabs'
import { Table, TableHeader, TableBody, TableRow, TableHead, TableCell } from '@/components/ui/Table'
import { PageHeader } from '@/components/layout/PageHeader'
import { formatCurrency, formatNumber } from '@/lib/utils'
import { useUser, useRoleAccess } from '@/contexts/UserContext'

// ============ Mock Data Generation ============

// 生成员工使用数据
const generateEmployeeUsage = (deptName: string) => {
  const employees = [
    { name: '张伟', role: '高级工程师' },
    { name: '李明', role: '架构师' },
    { name: '王芳', role: '产品经理' },
    { name: '陈静', role: '数据分析师' },
    { name: '赵磊', role: '前端工程师' },
    { name: '刘洋', role: '后端工程师' },
    { name: '杨帆', role: '测试工程师' },
    { name: '周婷', role: 'AI工程师' },
  ]

  return employees.map((emp, i) => ({
    id: `emp_${i}`,
    name: emp.name,
    role: emp.role,
    dept: deptName,
    budget: 5000 + Math.floor(Math.random() * 3000),
    used: Math.floor(Math.random() * 6000),
    requests: Math.floor(Math.random() * 5000) + 500,
    tokens: Math.floor(Math.random() * 500000) + 50000,
    topModel: ['GPT-4 Turbo', 'Claude 3 Opus', 'DeepSeek V3'][Math.floor(Math.random() * 3)],
  }))
}

// 部门数据
const departmentsData = [
  { id: 'dept_1', name: '研发中心', members: 156, budget: 100000, used: 98230, color: '#007AFF' },
  { id: 'dept_2', name: 'AI 实验室', members: 68, budget: 80000, used: 62150, color: '#5856D6' },
  { id: 'dept_3', name: '数据部门', members: 52, budget: 50000, used: 48320, color: '#FF2D55' },
  { id: 'dept_4', name: '产品部', members: 45, budget: 35000, used: 32100, color: '#34C759' },
  { id: 'dept_5', name: '客服中心', members: 38, budget: 30000, used: 25680, color: '#FF9500' },
  { id: 'dept_6', name: '市场部', members: 42, budget: 25000, used: 18050, color: '#8E8E93' },
]

// 模型使用数据
const modelUsageData = [
  { name: 'GPT-4 Turbo', value: 42, color: '#10a37f', cost: 156000 },
  { name: 'Claude 3 Opus', value: 28, color: '#d97757', cost: 89000 },
  { name: 'DeepSeek V3', value: 18, color: '#3b82f6', cost: 24000 },
  { name: '其他', value: 12, color: '#8E8E93', cost: 15530 },
]

// 月度趋势数据
const monthlyTrendData = Array.from({ length: 12 }, (_, i) => ({
  month: `${i + 1}月`,
  cost: Math.floor(Math.random() * 50000) + 200000,
  budget: 300000,
}))

// 日使用趋势
const dailyUsageData = Array.from({ length: 30 }, (_, i) => ({
  day: `${i + 1}`,
  cost: Math.floor(Math.random() * 500) + 100,
  requests: Math.floor(Math.random() * 200) + 50,
}))

// 年度预算
const annualBudget = {
  total: 5000000,
  used: 2845300,
  projected: 3800000,
}

const container = {
  hidden: { opacity: 0 },
  show: {
    opacity: 1,
    transition: { staggerChildren: 0.08 },
  },
}

const item = {
  hidden: { opacity: 0, y: 16 },
  show: { opacity: 1, y: 0 },
}

// ============ 高管视图组件 ============
function ExecutiveView() {
  const [activeTab, setActiveTab] = useState('overview')

  const tabs = [
    { id: 'overview', label: '总览' },
    { id: 'department', label: '部门成本' },
    { id: 'budget', label: '预算管理' },
  ]

  const totalCost = departmentsData.reduce((sum, d) => sum + d.used, 0)
  const totalBudget = departmentsData.reduce((sum, d) => sum + d.budget, 0)
  const budgetUsage = (annualBudget.used / annualBudget.total) * 100

  return (
    <div>
      <PageHeader
        title="成本中心"
        description={
          <div className="flex items-center gap-2">
            <span>全公司成本数据管理</span>
            <Badge variant="warning" size="sm">
              <Crown size={12} className="mr-1" />
              高管视图
            </Badge>
          </div>
        }
        action={
          <Button variant="secondary" icon={<Download size={18} />}>
            导出报表
          </Button>
        }
        tabs={
          <Tabs tabs={tabs} activeTab={activeTab} onChange={setActiveTab} className="mt-4" />
        }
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
            {/* Annual Budget Overview */}
            <motion.div variants={item}>
              <Card className="p-6">
                <div className="flex items-center justify-between mb-6">
                  <div>
                    <h3 className="text-lg font-semibold text-ink-900">
                      2024 年度预算概览
                    </h3>
                    <p className="text-sm text-ink-500 mt-0.5">已过去 1/12 个月</p>
                  </div>
                  <Badge variant={budgetUsage > 80 ? 'warning' : 'success'}>
                    {budgetUsage > 100 ? '超支' : budgetUsage > 80 ? '接近预算' : '预算内'}
                  </Badge>
                </div>

                <div className="grid grid-cols-2 md:grid-cols-4 gap-6 mb-6">
                  <div>
                    <p className="text-xs font-medium text-ink-500 uppercase tracking-wide">
                      年度预算
                    </p>
                    <p className="mt-1 text-2xl font-bold text-ink-900">
                      {formatCurrency(annualBudget.total)}
                    </p>
                  </div>
                  <div>
                    <p className="text-xs font-medium text-ink-500 uppercase tracking-wide">
                      已使用
                    </p>
                    <p className="mt-1 text-2xl font-bold text-accent-500">
                      {formatCurrency(annualBudget.used)}
                    </p>
                  </div>
                  <div>
                    <p className="text-xs font-medium text-ink-500 uppercase tracking-wide">
                      剩余
                    </p>
                    <p className="mt-1 text-2xl font-bold text-ink-400">
                      {formatCurrency(annualBudget.total - annualBudget.used)}
                    </p>
                  </div>
                  <div className="bg-ink-50 rounded-lg p-4 border border-ink-100">
                    <p className="text-xs font-medium text-ink-500">预计全年</p>
                    <p className="mt-1 text-xl font-semibold text-ink-900">
                      {formatCurrency(annualBudget.projected)}
                    </p>
                    <p className="text-xs text-success-500 mt-0.5">
                      预算内 ({((annualBudget.projected / annualBudget.total) * 100).toFixed(0)}%)
                    </p>
                  </div>
                </div>

                <div>
                  <div className="flex justify-between text-sm mb-2">
                    <span className="text-ink-500">预算进度</span>
                    <span className="font-medium text-ink-900">
                      {budgetUsage.toFixed(1)}%
                    </span>
                  </div>
                  <Progress
                    value={budgetUsage}
                    max={100}
                    size="lg"
                    variant={budgetUsage > 80 ? 'warning' : 'default'}
                  />
                  <div className="flex justify-between mt-2 text-xs text-ink-400">
                    <span>1月</span>
                    <span>12月</span>
                  </div>
                </div>
              </Card>
            </motion.div>

            {/* Charts */}
            <div className="grid grid-cols-1 lg:grid-cols-2 gap-6">
              <motion.div variants={item}>
                <Card>
                  <CardHeader>
                    <CardTitle>成本构成 (按部门)</CardTitle>
                  </CardHeader>
                  <CardContent>
                    <div className="h-72">
                      <ResponsiveContainer width="100%" height="100%">
                        <PieChart>
                          <Pie
                            data={departmentsData}
                            innerRadius={70}
                            outerRadius={100}
                            paddingAngle={3}
                            dataKey="used"
                            nameKey="name"
                          >
                            {departmentsData.map((entry, index) => (
                              <Cell key={`cell-${index}`} fill={entry.color} />
                            ))}
                          </Pie>
                          <Tooltip
                            formatter={(value: number) => formatCurrency(value)}
                            contentStyle={{
                              borderRadius: '12px',
                              border: 'none',
                              boxShadow: '0 4px 12px rgba(0,0,0,0.1)',
                            }}
                          />
                          <Legend
                            iconType="circle"
                            iconSize={8}
                            layout="vertical"
                            align="right"
                            verticalAlign="middle"
                            formatter={(value) => (
                              <span className="text-xs text-ink-600">{value}</span>
                            )}
                          />
                        </PieChart>
                      </ResponsiveContainer>
                    </div>
                    <div className="text-center mt-4">
                      <p className="text-sm text-ink-500">本月总成本</p>
                      <p className="text-2xl font-bold text-ink-900">
                        {formatCurrency(totalCost)}
                      </p>
                    </div>
                  </CardContent>
                </Card>
              </motion.div>

              <motion.div variants={item}>
                <Card>
                  <CardHeader>
                    <CardTitle>成本构成 (按模型)</CardTitle>
                  </CardHeader>
                  <CardContent>
                    <div className="h-72">
                      <ResponsiveContainer width="100%" height="100%">
                        <BarChart data={modelUsageData} layout="vertical">
                          <CartesianGrid strokeDasharray="3 3" horizontal={true} vertical={false} stroke="#E5E5EA" />
                          <XAxis
                            type="number"
                            axisLine={false}
                            tickLine={false}
                            tick={{ fill: '#8E8E93', fontSize: 12 }}
                            tickFormatter={(v) => formatCurrency(v)}
                          />
                          <YAxis
                            type="category"
                            dataKey="name"
                            axisLine={false}
                            tickLine={false}
                            tick={{ fill: '#8E8E93', fontSize: 12 }}
                            width={100}
                          />
                          <Tooltip
                            formatter={(value: number) => formatCurrency(value)}
                            contentStyle={{
                              borderRadius: '12px',
                              border: 'none',
                              boxShadow: '0 4px 12px rgba(0,0,0,0.1)',
                            }}
                          />
                          <Bar dataKey="cost" radius={[0, 4, 4, 0]}>
                            {modelUsageData.map((entry, index) => (
                              <Cell key={`cell-${index}`} fill={entry.color} />
                            ))}
                          </Bar>
                        </BarChart>
                      </ResponsiveContainer>
                    </div>
                  </CardContent>
                </Card>
              </motion.div>
            </div>

            {/* Monthly Trend */}
            <motion.div variants={item}>
              <Card>
                <CardHeader>
                  <CardTitle>月度成本趋势</CardTitle>
                </CardHeader>
                <CardContent>
                  <div className="h-64">
                    <ResponsiveContainer width="100%" height="100%">
                      <AreaChart data={monthlyTrendData}>
                        <CartesianGrid strokeDasharray="3 3" stroke="#E5E5EA" />
                        <XAxis dataKey="month" axisLine={false} tickLine={false} tick={{ fill: '#8E8E93', fontSize: 12 }} />
                        <YAxis axisLine={false} tickLine={false} tick={{ fill: '#8E8E93', fontSize: 12 }} tickFormatter={(v) => `¥${v/1000}k`} />
                        <Tooltip formatter={(value: number) => formatCurrency(value)} />
                        <Area type="monotone" dataKey="cost" stroke="#007AFF" fill="#007AFF" fillOpacity={0.1} strokeWidth={2} />
                        <Line type="monotone" dataKey="budget" stroke="#FF9500" strokeDasharray="5 5" strokeWidth={2} dot={false} />
                      </AreaChart>
                    </ResponsiveContainer>
                  </div>
                  <div className="flex items-center justify-center gap-6 mt-4">
                    <div className="flex items-center gap-2">
                      <div className="w-3 h-3 rounded-full bg-accent-500" />
                      <span className="text-sm text-ink-600">实际成本</span>
                    </div>
                    <div className="flex items-center gap-2">
                      <div className="w-3 h-0.5 bg-warning-500" style={{ borderStyle: 'dashed' }} />
                      <span className="text-sm text-ink-600">预算线</span>
                    </div>
                  </div>
                </CardContent>
              </Card>
            </motion.div>
          </>
        )}

        {activeTab === 'department' && (
          <motion.div variants={item}>
            <Card className="overflow-hidden">
              <CardHeader
                action={
                  <Button variant="secondary" size="sm" icon={<Download size={16} />}>
                    导出
                  </Button>
                }
              >
                <CardTitle>部门成本详情 (2024年1月)</CardTitle>
              </CardHeader>
              <Table>
                <TableHeader>
                  <TableRow hover={false}>
                    <TableHead>部门</TableHead>
                    <TableHead>成员</TableHead>
                    <TableHead align="right">已用预算</TableHead>
                    <TableHead align="right">月度预算</TableHead>
                    <TableHead align="right">使用率</TableHead>
                    <TableHead align="right">状态</TableHead>
                  </TableRow>
                </TableHeader>
                <TableBody>
                  {departmentsData.map((dept) => {
                    const usage = (dept.used / dept.budget) * 100
                    return (
                      <TableRow key={dept.id}>
                        <TableCell>
                          <div className="flex items-center gap-3">
                            <div className="w-8 h-8 rounded-lg bg-accent-500/10 flex items-center justify-center">
                              <Building2 size={16} className="text-accent-500" />
                            </div>
                            <span className="font-medium text-ink-900">{dept.name}</span>
                          </div>
                        </TableCell>
                        <TableCell className="text-ink-600">{dept.members}</TableCell>
                        <TableCell align="right" className="font-mono">
                          {formatCurrency(dept.used)}
                        </TableCell>
                        <TableCell align="right" className="font-mono text-ink-500">
                          {formatCurrency(dept.budget)}
                        </TableCell>
                        <TableCell align="right">
                          <div className="flex items-center justify-end gap-3">
                            <Progress value={usage} max={100} size="sm" className="w-20" variant={usage > 90 ? 'warning' : 'default'} />
                            <span className="text-sm font-medium w-12 text-right">{usage.toFixed(0)}%</span>
                          </div>
                        </TableCell>
                        <TableCell align="right">
                          <Badge variant={usage > 90 ? 'warning' : 'success'}>
                            {usage > 100 ? '超支' : usage > 90 ? '警告' : '正常'}
                          </Badge>
                        </TableCell>
                      </TableRow>
                    )
                  })}
                </TableBody>
              </Table>
            </Card>
          </motion.div>
        )}

        {activeTab === 'budget' && (
          <>
            {/* Info Alert */}
            <motion.div variants={item}>
              <Card className="p-4 bg-accent-500/5 border-accent-500/20">
                <div className="flex items-start gap-3">
                  <AlertCircle size={20} className="text-accent-500 shrink-0 mt-0.5" />
                  <div>
                    <h4 className="font-medium text-ink-900 mb-1">预算控制说明</h4>
                    <p className="text-sm text-ink-600">
                      当部门预算使用率达到 80% 时，系统将发送警告邮件给部门管理员。
                      达到 100% 时，将触发超支告警，但不会自动阻断 API 调用。
                    </p>
                  </div>
                </div>
              </Card>
            </motion.div>

            {/* Budget Cards */}
            <div className="grid grid-cols-1 md:grid-cols-2 gap-6">
              {departmentsData.map((dept) => {
                const usage = (dept.used / dept.budget) * 100
                const isWarning = usage > 80

                return (
                  <motion.div key={dept.id} variants={item}>
                    <Card className="p-6">
                      <div className="flex items-start justify-between mb-4">
                        <div className="flex items-center gap-3">
                          <div className="w-10 h-10 rounded-lg bg-ink-100 flex items-center justify-center">
                            <Building2 size={20} className="text-ink-600" />
                          </div>
                          <div>
                            <h4 className="font-semibold text-ink-900">{dept.name}</h4>
                            <p className="text-xs text-ink-500">{dept.members} 名成员</p>
                          </div>
                        </div>
                        {isWarning && (
                          <AlertTriangle size={20} className="text-warning-500" />
                        )}
                      </div>

                      <div className="flex items-center justify-between mb-4">
                        <CircularProgress
                          value={usage}
                          max={100}
                          size={80}
                          strokeWidth={6}
                          variant={usage > 90 ? 'warning' : 'default'}
                        />
                        <div className="text-right">
                          <p className="text-2xl font-bold text-ink-900">
                            {formatCurrency(dept.used)}
                          </p>
                          <p className="text-sm text-ink-500">
                            / {formatCurrency(dept.budget)}
                          </p>
                        </div>
                      </div>

                      <div className="flex items-center justify-between pt-4 border-t border-ink-100">
                        <div className="text-xs text-ink-500">
                          <span>预警线: </span>
                          <span className="font-medium text-ink-700">80%</span>
                        </div>
                        <Button variant="ghost" size="sm">
                          调整预算
                        </Button>
                      </div>
                    </Card>
                  </motion.div>
                )
              })}
            </div>
          </>
        )}
      </motion.div>
    </div>
  )
}

// ============ 部门负责人视图组件 ============
function ManagerView({ userDept }: { userDept: string }) {
  const [activeTab, setActiveTab] = useState('overview')

  const tabs = [
    { id: 'overview', label: '部门概览' },
    { id: 'members', label: '成员成本' },
  ]

  // 获取当前部门数据
  const currentDept = departmentsData.find(d => d.name === userDept) || departmentsData[0]
  const deptUsage = (currentDept.used / currentDept.budget) * 100
  const employees = generateEmployeeUsage(currentDept.name)

  // 部门模型使用分布
  const deptModelUsage = [
    { name: 'GPT-4 Turbo', value: 45, cost: Math.floor(currentDept.used * 0.45), color: '#10a37f' },
    { name: 'Claude 3 Opus', value: 30, cost: Math.floor(currentDept.used * 0.30), color: '#d97757' },
    { name: 'DeepSeek V3', value: 15, cost: Math.floor(currentDept.used * 0.15), color: '#3b82f6' },
    { name: '其他', value: 10, cost: Math.floor(currentDept.used * 0.10), color: '#8E8E93' },
  ]

  return (
    <div>
      <PageHeader
        title="成本中心"
        description={
          <div className="flex items-center gap-2">
            <span>{currentDept.name} 成本管理</span>
            <Badge variant="info" size="sm">
              <Briefcase size={12} className="mr-1" />
              部门负责人视图
            </Badge>
          </div>
        }
        action={
          <Button variant="secondary" icon={<Download size={18} />}>
            导出报表
          </Button>
        }
        tabs={
          <Tabs tabs={tabs} activeTab={activeTab} onChange={setActiveTab} className="mt-4" />
        }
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
            {/* Department Budget Card */}
            <motion.div variants={item}>
              <Card className="p-6">
                <div className="flex items-center justify-between mb-6">
                  <div className="flex items-center gap-4">
                    <div className="w-12 h-12 rounded-lg bg-accent-500/10 flex items-center justify-center">
                      <Building2 size={24} className="text-accent-500" />
                    </div>
                    <div>
                      <h3 className="text-lg font-semibold text-ink-900">
                        {currentDept.name} 预算
                      </h3>
                      <p className="text-sm text-ink-500 mt-0.5">{currentDept.members} 名成员</p>
                    </div>
                  </div>
                  <Badge variant={deptUsage > 90 ? 'warning' : deptUsage > 80 ? 'info' : 'success'}>
                    {deptUsage > 100 ? '超支' : deptUsage > 90 ? '接近预算' : '预算内'}
                  </Badge>
                </div>

                <div className="grid grid-cols-2 md:grid-cols-4 gap-6 mb-6">
                  <div>
                    <p className="text-xs font-medium text-ink-500 uppercase tracking-wide">
                      月度预算
                    </p>
                    <p className="mt-1 text-2xl font-bold text-ink-900">
                      {formatCurrency(currentDept.budget)}
                    </p>
                  </div>
                  <div>
                    <p className="text-xs font-medium text-ink-500 uppercase tracking-wide">
                      已使用
                    </p>
                    <p className="mt-1 text-2xl font-bold text-accent-500">
                      {formatCurrency(currentDept.used)}
                    </p>
                  </div>
                  <div>
                    <p className="text-xs font-medium text-ink-500 uppercase tracking-wide">
                      剩余
                    </p>
                    <p className="mt-1 text-2xl font-bold text-success-500">
                      {formatCurrency(currentDept.budget - currentDept.used)}
                    </p>
                  </div>
                  <div>
                    <p className="text-xs font-medium text-ink-500 uppercase tracking-wide">
                      人均成本
                    </p>
                    <p className="mt-1 text-2xl font-bold text-ink-600">
                      {formatCurrency(Math.floor(currentDept.used / currentDept.members))}
                    </p>
                  </div>
                </div>

                <div>
                  <div className="flex justify-between text-sm mb-2">
                    <span className="text-ink-500">预算使用进度</span>
                    <span className="font-medium text-ink-900">
                      {deptUsage.toFixed(1)}%
                    </span>
                  </div>
                  <Progress
                    value={deptUsage}
                    max={100}
                    size="lg"
                    variant={deptUsage > 90 ? 'warning' : 'default'}
                  />
                </div>
              </Card>
            </motion.div>

            {/* Department Model Usage */}
            <div className="grid grid-cols-1 lg:grid-cols-2 gap-6">
              <motion.div variants={item}>
                <Card>
                  <CardHeader>
                    <CardTitle>部门模型使用分布</CardTitle>
                  </CardHeader>
                  <CardContent>
                    <div className="h-64">
                      <ResponsiveContainer width="100%" height="100%">
                        <PieChart>
                          <Pie
                            data={deptModelUsage}
                            innerRadius={60}
                            outerRadius={90}
                            paddingAngle={3}
                            dataKey="cost"
                            nameKey="name"
                          >
                            {deptModelUsage.map((entry, index) => (
                              <Cell key={`cell-${index}`} fill={entry.color} />
                            ))}
                          </Pie>
                          <Tooltip
                            formatter={(value: number) => formatCurrency(value)}
                            contentStyle={{
                              borderRadius: '12px',
                              border: 'none',
                              boxShadow: '0 4px 12px rgba(0,0,0,0.1)',
                            }}
                          />
                          <Legend
                            iconType="circle"
                            iconSize={8}
                          />
                        </PieChart>
                      </ResponsiveContainer>
                    </div>
                  </CardContent>
                </Card>
              </motion.div>

              <motion.div variants={item}>
                <Card>
                  <CardHeader>
                    <CardTitle>本月使用趋势</CardTitle>
                  </CardHeader>
                  <CardContent>
                    <div className="h-64">
                      <ResponsiveContainer width="100%" height="100%">
                        <AreaChart data={dailyUsageData}>
                          <CartesianGrid strokeDasharray="3 3" stroke="#E5E5EA" />
                          <XAxis dataKey="day" axisLine={false} tickLine={false} tick={{ fill: '#8E8E93', fontSize: 12 }} />
                          <YAxis axisLine={false} tickLine={false} tick={{ fill: '#8E8E93', fontSize: 12 }} tickFormatter={(v) => `¥${v}`} />
                          <Tooltip formatter={(value: number, name: string) => [name === 'cost' ? formatCurrency(value) : value, name === 'cost' ? '成本' : '请求数']} />
                          <Area type="monotone" dataKey="cost" stroke="#007AFF" fill="#007AFF" fillOpacity={0.1} strokeWidth={2} />
                        </AreaChart>
                      </ResponsiveContainer>
                    </div>
                  </CardContent>
                </Card>
              </motion.div>
            </div>

            {/* Top Users */}
            <motion.div variants={item}>
              <Card>
                <CardHeader>
                  <CardTitle>成本 Top 5 成员</CardTitle>
                </CardHeader>
                <CardContent>
                  <div className="space-y-4">
                    {employees.sort((a, b) => b.used - a.used).slice(0, 5).map((emp, idx) => {
                      const usage = (emp.used / emp.budget) * 100
                      return (
                        <div key={emp.id} className="flex items-center gap-4">
                          <div className="w-8 h-8 rounded-full bg-ink-100 flex items-center justify-center text-sm font-bold text-ink-600">
                            {idx + 1}
                          </div>
                          <div className="flex-1 min-w-0">
                            <div className="flex items-center justify-between mb-1">
                              <div>
                                <span className="font-medium text-ink-900">{emp.name}</span>
                                <span className="text-ink-500 text-sm ml-2">{emp.role}</span>
                              </div>
                              <span className="font-mono font-medium text-ink-900">
                                {formatCurrency(emp.used)}
                              </span>
                            </div>
                            <Progress value={usage} max={100} size="sm" variant={usage > 100 ? 'warning' : 'default'} />
                          </div>
                        </div>
                      )
                    })}
                  </div>
                </CardContent>
              </Card>
            </motion.div>
          </>
        )}

        {activeTab === 'members' && (
          <motion.div variants={item}>
            <Card className="overflow-hidden">
              <CardHeader
                action={
                  <Button variant="secondary" size="sm" icon={<Download size={16} />}>
                    导出
                  </Button>
                }
              >
                <CardTitle>成员成本详情</CardTitle>
              </CardHeader>
              <Table>
                <TableHeader>
                  <TableRow hover={false}>
                    <TableHead>成员</TableHead>
                    <TableHead>角色</TableHead>
                    <TableHead align="right">请求数</TableHead>
                    <TableHead align="right">Token 用量</TableHead>
                    <TableHead align="right">已用预算</TableHead>
                    <TableHead align="right">个人预算</TableHead>
                    <TableHead align="right">状态</TableHead>
                  </TableRow>
                </TableHeader>
                <TableBody>
                  {employees.map((emp) => {
                    const usage = (emp.used / emp.budget) * 100
                    return (
                      <TableRow key={emp.id}>
                        <TableCell>
                          <div className="flex items-center gap-3">
                            <div className="w-8 h-8 rounded-full bg-gradient-to-br from-accent-500 to-accent-700 flex items-center justify-center text-white font-bold text-sm">
                              {emp.name[0]}
                            </div>
                            <span className="font-medium text-ink-900">{emp.name}</span>
                          </div>
                        </TableCell>
                        <TableCell className="text-ink-600">{emp.role}</TableCell>
                        <TableCell align="right" className="font-mono">
                          {formatNumber(emp.requests)}
                        </TableCell>
                        <TableCell align="right" className="font-mono">
                          {formatNumber(emp.tokens)}
                        </TableCell>
                        <TableCell align="right" className="font-mono">
                          {formatCurrency(emp.used)}
                        </TableCell>
                        <TableCell align="right" className="font-mono text-ink-500">
                          {formatCurrency(emp.budget)}
                        </TableCell>
                        <TableCell align="right">
                          <Badge variant={usage > 100 ? 'error' : usage > 80 ? 'warning' : 'success'}>
                            {usage > 100 ? '超支' : usage > 80 ? '接近' : '正常'}
                          </Badge>
                        </TableCell>
                      </TableRow>
                    )
                  })}
                </TableBody>
              </Table>
            </Card>
          </motion.div>
        )}
      </motion.div>
    </div>
  )
}

// ============ 员工视图组件 ============
function EmployeeView({ userDept, userName }: { userDept: string; userName: string }) {
  // 获取当前部门数据（概况）
  const currentDept = departmentsData.find(d => d.name === userDept) || departmentsData[0]
  const deptUsage = (currentDept.used / currentDept.budget) * 100

  // 个人使用数据（没有预算概念，只有使用量）
  const personalData = {
    used: 3280,
    requests: 1856,
    tokens: 425600,
    topModel: 'Claude 3 Opus',
    avgDaily: 156,
  }

  // 个人日使用趋势
  const personalDailyData = Array.from({ length: 30 }, (_, i) => ({
    day: `${i + 1}`,
    cost: Math.floor(Math.random() * 200) + 50,
    requests: Math.floor(Math.random() * 100) + 20,
  }))

  // 个人模型使用
  const personalModelUsage = [
    { name: 'Claude 3 Opus', value: 45, cost: 1476, color: '#d97757' },
    { name: 'GPT-4 Turbo', value: 35, cost: 1148, color: '#10a37f' },
    { name: 'DeepSeek V3', value: 20, cost: 656, color: '#3b82f6' },
  ]

  return (
    <div>
      <PageHeader
        title="成本中心"
        description={
          <div className="flex items-center gap-2">
            <span>个人使用情况</span>
            <Badge variant="success" size="sm">
              <User size={12} className="mr-1" />
              员工视图
            </Badge>
          </div>
        }
      />

      <motion.div
        variants={container}
        initial="hidden"
        animate="show"
        className="space-y-6"
      >
        {/* Department Summary - 只显示概况 */}
        <motion.div variants={item}>
          <Card className="p-6 bg-gradient-to-r from-ink-50 to-white border-ink-100">
            <div className="flex items-center gap-4 mb-4">
              <div className="w-10 h-10 rounded-lg bg-ink-200 flex items-center justify-center">
                <Building2 size={20} className="text-ink-600" />
              </div>
              <div>
                <h3 className="text-lg font-semibold text-ink-900">{currentDept.name}</h3>
                <p className="text-sm text-ink-500">部门预算概况</p>
              </div>
            </div>

            <div className="grid grid-cols-3 gap-4">
              <div className="text-center p-4 bg-white rounded-lg border border-ink-100">
                <p className="text-xs text-ink-500 mb-1">预算使用率</p>
                <p className="text-2xl font-bold text-ink-900">{deptUsage.toFixed(0)}%</p>
              </div>
              <div className="text-center p-4 bg-white rounded-lg border border-ink-100">
                <p className="text-xs text-ink-500 mb-1">部门成员</p>
                <p className="text-2xl font-bold text-ink-900">{currentDept.members}</p>
              </div>
              <div className="text-center p-4 bg-white rounded-lg border border-ink-100">
                <p className="text-xs text-ink-500 mb-1">状态</p>
                <Badge variant={deptUsage > 90 ? 'warning' : 'success'} className="mt-1">
                  {deptUsage > 100 ? '超支' : deptUsage > 90 ? '接近预算' : '预算内'}
                </Badge>
              </div>
            </div>

            <div className="mt-4 p-3 bg-accent-500/5 rounded-lg border border-accent-500/10">
              <div className="flex items-start gap-2">
                <EyeOff size={16} className="text-accent-500 shrink-0 mt-0.5" />
                <p className="text-xs text-ink-600">
                  为保护隐私，您只能查看部门预算概况，无法查看具体金额和其他成员数据
                </p>
              </div>
            </div>
          </Card>
        </motion.div>

        {/* Personal Usage Card - 无预算概念 */}
        <motion.div variants={item}>
          <Card className="p-6">
            <div className="flex items-center gap-4 mb-6">
              <div className="w-12 h-12 rounded-full bg-gradient-to-br from-accent-500 to-accent-700 flex items-center justify-center text-white font-bold text-lg">
                {userName[0]}
              </div>
              <div>
                <h3 className="text-lg font-semibold text-ink-900">我的使用情况</h3>
                <p className="text-sm text-ink-500 mt-0.5">{userName} · {currentDept.name}</p>
              </div>
            </div>

            <div className="grid grid-cols-2 md:grid-cols-4 gap-6">
              <div>
                <p className="text-xs font-medium text-ink-500 uppercase tracking-wide">
                  本月成本
                </p>
                <p className="mt-1 text-2xl font-bold text-accent-500">
                  {formatCurrency(personalData.used)}
                </p>
              </div>
              <div>
                <p className="text-xs font-medium text-ink-500 uppercase tracking-wide">
                  本月请求
                </p>
                <p className="mt-1 text-2xl font-bold text-ink-900">
                  {formatNumber(personalData.requests)}
                </p>
              </div>
              <div>
                <p className="text-xs font-medium text-ink-500 uppercase tracking-wide">
                  Token 用量
                </p>
                <p className="mt-1 text-2xl font-bold text-ink-900">
                  {formatNumber(personalData.tokens)}
                </p>
              </div>
              <div>
                <p className="text-xs font-medium text-ink-500 uppercase tracking-wide">
                  日均成本
                </p>
                <p className="mt-1 text-2xl font-bold text-ink-600">
                  {formatCurrency(personalData.avgDaily)}
                </p>
              </div>
            </div>
          </Card>
        </motion.div>

        {/* Personal Stats */}
        <div className="grid grid-cols-2 md:grid-cols-3 gap-4">
          <motion.div variants={item}>
            <StatCard
              title="常用模型"
              value={personalData.topModel}
              icon={<Briefcase size={20} />}
            />
          </motion.div>
          <motion.div variants={item}>
            <StatCard
              title="请求增长"
              value="+12%"
              subtitle="相比上月"
              icon={<Zap size={20} />}
              trend={{ value: '较活跃', direction: 'up' }}
            />
          </motion.div>
          <motion.div variants={item}>
            <StatCard
              title="Token 增长"
              value="+8%"
              subtitle="相比上月"
              icon={<BarChart3 size={20} />}
              trend={{ value: '正常', direction: 'neutral' }}
            />
          </motion.div>
        </div>

        {/* Personal Charts */}
        <div className="grid grid-cols-1 lg:grid-cols-2 gap-6">
          <motion.div variants={item}>
            <Card>
              <CardHeader>
                <CardTitle>我的使用趋势</CardTitle>
              </CardHeader>
              <CardContent>
                <div className="h-64">
                  <ResponsiveContainer width="100%" height="100%">
                    <AreaChart data={personalDailyData}>
                      <CartesianGrid strokeDasharray="3 3" stroke="#E5E5EA" />
                      <XAxis dataKey="day" axisLine={false} tickLine={false} tick={{ fill: '#8E8E93', fontSize: 12 }} />
                      <YAxis axisLine={false} tickLine={false} tick={{ fill: '#8E8E93', fontSize: 12 }} tickFormatter={(v) => `¥${v}`} />
                      <Tooltip formatter={(value: number) => formatCurrency(value)} />
                      <Area type="monotone" dataKey="cost" stroke="#007AFF" fill="#007AFF" fillOpacity={0.1} strokeWidth={2} />
                    </AreaChart>
                  </ResponsiveContainer>
                </div>
              </CardContent>
            </Card>
          </motion.div>

          <motion.div variants={item}>
            <Card>
              <CardHeader>
                <CardTitle>我的模型使用分布</CardTitle>
              </CardHeader>
              <CardContent>
                <div className="h-64">
                  <ResponsiveContainer width="100%" height="100%">
                    <PieChart>
                      <Pie
                        data={personalModelUsage}
                        innerRadius={60}
                        outerRadius={90}
                        paddingAngle={3}
                        dataKey="cost"
                        nameKey="name"
                      >
                        {personalModelUsage.map((entry, index) => (
                          <Cell key={`cell-${index}`} fill={entry.color} />
                        ))}
                      </Pie>
                      <Tooltip
                        formatter={(value: number) => formatCurrency(value)}
                        contentStyle={{
                          borderRadius: '12px',
                          border: 'none',
                          boxShadow: '0 4px 12px rgba(0,0,0,0.1)',
                        }}
                      />
                      <Legend iconType="circle" iconSize={8} />
                    </PieChart>
                  </ResponsiveContainer>
                </div>
              </CardContent>
            </Card>
          </motion.div>
        </div>

        {/* Tips */}
        <motion.div variants={item}>
          <Card className="p-4 bg-success-500/5 border-success-500/20">
            <div className="flex items-start gap-3">
              <TrendingDown size={20} className="text-success-500 shrink-0 mt-0.5" />
              <div>
                <h4 className="font-medium text-ink-900 mb-1">省钱小贴士</h4>
                <p className="text-sm text-ink-600">
                  DeepSeek V3 的价格只有 GPT-4 的 1/10，对于代码生成和简单问答任务，可以考虑切换到更经济的模型。
                </p>
              </div>
            </div>
          </Card>
        </motion.div>
      </motion.div>
    </div>
  )
}

// ============ 主组件 ============
export function CostCenter() {
  const { user } = useUser()
  const { isExecutive, isManager } = useRoleAccess()

  if (isExecutive) {
    return <ExecutiveView />
  }

  if (isManager) {
    return <ManagerView userDept={user?.dept || '研发中心'} />
  }

  return <EmployeeView userDept={user?.dept || '研发中心'} userName={user?.name || '员工'} />
}
