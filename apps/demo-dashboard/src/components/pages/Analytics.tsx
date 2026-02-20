import React, { useState } from 'react'
import { motion } from 'framer-motion'
import {
  BarChart3,
  TrendingUp,
  Users,
  Building2,
  Server,
  DollarSign,
  Cpu,
  Clock,
  Zap,
  Filter,
  Download,
  RefreshCw,
  ChevronRight,
  AlertCircle,
  ArrowUpRight,
  ArrowDownRight,
} from 'lucide-react'
import {
  BarChart,
  Bar,
  XAxis,
  YAxis,
  CartesianGrid,
  Tooltip,
  ResponsiveContainer,
  PieChart,
  Pie,
  Cell,
  LineChart,
  Line,
  AreaChart,
  Area,
  Legend,
  RadarChart,
  Radar,
  PolarGrid,
  PolarAngleAxis,
  PolarRadiusAxis,
} from 'recharts'
import { Card, CardHeader, CardTitle, CardContent, StatCard } from '@/components/ui/Card'
import { Button } from '@/components/ui/Button'
import { Badge } from '@/components/ui/Badge'
import { Tabs } from '@/components/ui/Tabs'
import { Table, TableHeader, TableBody, TableRow, TableHead, TableCell } from '@/components/ui/Table'
import { PageHeader } from '@/components/layout/PageHeader'
import { formatNumber, formatCurrency } from '@/lib/utils'
import {
  analysisTemplates,
  modelAnalytics,
  userAnalytics,
  hourlyDistribution,
  deptCostData,
  usageTrendData,
} from '@/lib/mockData'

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

// Icon mapping
const iconMap: Record<string, React.ElementType> = {
  Cpu: Cpu,
  Building2: Building2,
  Users: Users,
  TrendingUp: TrendingUp,
  Server: Server,
  DollarSign: DollarSign,
}

export function Analytics() {
  const [selectedTemplate, setSelectedTemplate] = useState<string | null>(null)
  const [timeRange, setTimeRange] = useState<'7d' | '30d' | '90d'>('30d')

  const renderTemplateDetail = () => {
    switch (selectedTemplate) {
      case 'tpl_1':
        return <ModelAnalysis />
      case 'tpl_2':
        return <DepartmentAnalysis />
      case 'tpl_3':
        return <UserAnalysis />
      case 'tpl_4':
        return <TimeAnalysis />
      case 'tpl_5':
        return <EndpointAnalysis />
      case 'tpl_6':
        return <CostOptimization />
      default:
        return null
    }
  }

  if (selectedTemplate) {
    const template = analysisTemplates.find(t => t.id === selectedTemplate)
    return (
      <div>
        <PageHeader
          title={
            <div className="flex items-center gap-3">
              <button
                onClick={() => setSelectedTemplate(null)}
                className="p-2 hover:bg-ink-100 rounded-lg transition-colors"
              >
                <ChevronRight size={20} className="text-ink-600 rotate-180" />
              </button>
              <span>{template?.name}</span>
            </div>
          }
          description={template?.description}
          action={
            <div className="flex items-center gap-2">
              <div className="flex items-center gap-1 bg-ink-100 rounded-lg p-1">
                {(['7d', '30d', '90d'] as const).map(range => (
                  <button
                    key={range}
                    onClick={() => setTimeRange(range)}
                    className={`px-3 py-1.5 text-sm rounded-lg transition-colors ${
                      timeRange === range
                        ? 'bg-white shadow-sm text-ink-900 font-medium'
                        : 'text-ink-500 hover:text-ink-700'
                    }`}
                  >
                    {range === '7d' ? '7天' : range === '30d' ? '30天' : '90天'}
                  </button>
                ))}
              </div>
              <Button variant="secondary" icon={<Download size={16} />}>
                导出
              </Button>
            </div>
          }
        />
        <motion.div
          variants={container}
          initial="hidden"
          animate="show"
          className="space-y-6"
        >
          {renderTemplateDetail()}
        </motion.div>
      </div>
    )
  }

  return (
    <div>
      <PageHeader
        title="分析中心"
        description="多维度数据分析，洞察使用模式"
        action={
          <Button variant="secondary" icon={<RefreshCw size={18} />}>
            刷新数据
          </Button>
        }
      />

      <motion.div
        variants={container}
        initial="hidden"
        animate="show"
        className="space-y-8"
      >
        {/* Quick Stats */}
        <div className="grid grid-cols-2 md:grid-cols-4 gap-4">
          <motion.div variants={item}>
            <StatCard
              title="本月请求总量"
              value={formatNumber(2847562)}
              subtitle="较上月 +23.5%"
              icon={<Zap size={20} />}
              trend={{ value: '+23.5%', direction: 'up' }}
            />
          </motion.div>
          <motion.div variants={item}>
            <StatCard
              title="Token 消耗"
              value={formatNumber(892500000)}
              subtitle="较上月 +18.2%"
              icon={<BarChart3 size={20} />}
              trend={{ value: '+18.2%', direction: 'up' }}
            />
          </motion.div>
          <motion.div variants={item}>
            <StatCard
              title="总成本"
              value={formatCurrency(284530)}
              subtitle="较上月 +15.8%"
              icon={<DollarSign size={20} />}
              trend={{ value: '+15.8%', direction: 'up' }}
            />
          </motion.div>
          <motion.div variants={item}>
            <StatCard
              title="活跃用户"
              value="342"
              subtitle="本月新增 12"
              icon={<Users size={20} />}
              trend={{ value: '+12', direction: 'up' }}
            />
          </motion.div>
        </div>

        {/* Analysis Templates */}
        <motion.div variants={item}>
          <h2 className="text-lg font-semibold text-ink-900 mb-4">选择分析维度</h2>
          <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-3 gap-4">
            {analysisTemplates.map(template => {
              const Icon = iconMap[template.icon] || BarChart3
              return (
                <Card
                  key={template.id}
                  hover
                  className="p-5 cursor-pointer group"
                  onClick={() => setSelectedTemplate(template.id)}
                >
                  <div className="flex items-start gap-4">
                    <div className="p-3 rounded-lg bg-accent-500/10 text-accent-500 group-hover:bg-accent-500 group-hover:text-white transition-colors">
                      <Icon size={24} />
                    </div>
                    <div className="flex-1">
                      <h3 className="font-semibold text-ink-900 mb-1 group-hover:text-accent-500 transition-colors">
                        {template.name}
                      </h3>
                      <p className="text-sm text-ink-500 mb-3">{template.description}</p>
                      <div className="flex flex-wrap gap-1.5">
                        {template.metrics.slice(0, 3).map(metric => (
                          <Badge key={metric} variant="neutral" size="sm">
                            {metric}
                          </Badge>
                        ))}
                      </div>
                    </div>
                    <ChevronRight size={20} className="text-ink-300 group-hover:text-accent-500 transition-colors" />
                  </div>
                </Card>
              )
            })}
          </div>
        </motion.div>

        {/* Quick Insights */}
        <motion.div variants={item}>
          <Card className="p-6">
            <h3 className="font-semibold text-ink-900 mb-4">快速洞察</h3>
            <div className="space-y-4">
              <div className="flex items-start gap-4 p-4 bg-accent-500/5 rounded-lg border border-accent-500/20">
                <div className="p-2 rounded-full bg-accent-500/10">
                  <TrendingUp size={18} className="text-accent-500" />
                </div>
                <div className="flex-1">
                  <h4 className="font-medium text-ink-900">GPT-4 使用量持续增长</h4>
                  <p className="text-sm text-ink-600 mt-0.5">
                    过去 7 天 GPT-4 Turbo 使用量增长 28%，主要来自研发中心团队
                  </p>
                </div>
                <Button variant="ghost" size="sm">查看详情</Button>
              </div>

              <div className="flex items-start gap-4 p-4 bg-warning-500/5 rounded-lg border border-warning-500/20">
                <div className="p-2 rounded-full bg-warning-500/10">
                  <AlertCircle size={18} className="text-warning-500" />
                </div>
                <div className="flex-1">
                  <h4 className="font-medium text-ink-900">成本优化建议</h4>
                  <p className="text-sm text-ink-600 mt-0.5">
                    发现 35% 的简单查询使用了 GPT-4，切换到 GPT-3.5 可节省约 ¥12,000/月
                  </p>
                </div>
                <Button variant="ghost" size="sm">优化分析</Button>
              </div>

              <div className="flex items-start gap-4 p-4 bg-success-500/5 rounded-lg border border-success-500/20">
                <div className="p-2 rounded-full bg-success-500/10">
                  <Users size={18} className="text-success-500" />
                </div>
                <div className="flex-1">
                  <h4 className="font-medium text-ink-900">新用户采用率提升</h4>
                  <p className="text-sm text-ink-600 mt-0.5">
                    本周新增 12 位活跃用户，产品部门采用率从 45% 提升到 68%
                  </p>
                </div>
                <Button variant="ghost" size="sm">用户分析</Button>
              </div>
            </div>
          </Card>
        </motion.div>
      </motion.div>
    </div>
  )
}

// 模型分析子页面
function ModelAnalysis() {
  return (
    <>
      <motion.div variants={item} className="grid grid-cols-1 lg:grid-cols-2 gap-6">
        <Card>
          <CardHeader>
            <CardTitle>模型使用量对比</CardTitle>
          </CardHeader>
          <CardContent>
            <div className="h-80">
              <ResponsiveContainer width="100%" height="100%">
                <BarChart data={modelAnalytics} layout="vertical">
                  <CartesianGrid strokeDasharray="3 3" horizontal={true} vertical={false} stroke="#E5E5EA" />
                  <XAxis type="number" axisLine={false} tickLine={false} tick={{ fill: '#8E8E93', fontSize: 12 }} />
                  <YAxis type="category" dataKey="model" axisLine={false} tickLine={false} tick={{ fill: '#8E8E93', fontSize: 12 }} width={100} />
                  <Tooltip formatter={(value: number) => formatNumber(value)} />
                  <Bar dataKey="requests" fill="#007AFF" radius={[0, 4, 4, 0]} />
                </BarChart>
              </ResponsiveContainer>
            </div>
          </CardContent>
        </Card>

        <Card>
          <CardHeader>
            <CardTitle>成本分布</CardTitle>
          </CardHeader>
          <CardContent>
            <div className="h-80">
              <ResponsiveContainer width="100%" height="100%">
                <PieChart>
                  <Pie
                    data={modelAnalytics}
                    innerRadius={70}
                    outerRadius={100}
                    paddingAngle={3}
                    dataKey="cost"
                    nameKey="model"
                  >
                    {modelAnalytics.map((_, index) => (
                      <Cell key={`cell-${index}`} fill={['#007AFF', '#5856D6', '#34C759', '#FF9500'][index]} />
                    ))}
                  </Pie>
                  <Tooltip formatter={(value: number) => formatCurrency(value)} />
                  <Legend />
                </PieChart>
              </ResponsiveContainer>
            </div>
          </CardContent>
        </Card>
      </motion.div>

      <motion.div variants={item}>
        <Card className="overflow-hidden">
          <CardHeader>
            <CardTitle>模型详细数据</CardTitle>
          </CardHeader>
          <Table>
            <TableHeader>
              <TableRow hover={false}>
                <TableHead>模型</TableHead>
                <TableHead>Provider</TableHead>
                <TableHead align="right">请求数</TableHead>
                <TableHead align="right">Token 用量</TableHead>
                <TableHead align="right">成本</TableHead>
                <TableHead align="right">平均延迟</TableHead>
                <TableHead align="right">错误率</TableHead>
                <TableHead align="right">趋势</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {modelAnalytics.map(model => (
                <TableRow key={model.model}>
                  <TableCell className="font-medium text-ink-900">{model.model}</TableCell>
                  <TableCell className="text-ink-600">{model.provider}</TableCell>
                  <TableCell align="right" className="font-mono">{formatNumber(model.requests)}</TableCell>
                  <TableCell align="right" className="font-mono">{formatNumber(model.tokens)}</TableCell>
                  <TableCell align="right" className="font-mono">{formatCurrency(model.cost)}</TableCell>
                  <TableCell align="right" className="font-mono">{model.avgLatency}ms</TableCell>
                  <TableCell align="right">
                    <Badge variant={model.errorRate > 0.2 ? 'warning' : 'success'} size="sm">
                      {model.errorRate}%
                    </Badge>
                  </TableCell>
                  <TableCell align="right">
                    <div className={`flex items-center justify-end gap-1 ${model.trend > 0 ? 'text-success-500' : 'text-error-500'}`}>
                      {model.trend > 0 ? <ArrowUpRight size={14} /> : <ArrowDownRight size={14} />}
                      <span className="text-sm font-medium">{Math.abs(model.trend)}%</span>
                    </div>
                  </TableCell>
                </TableRow>
              ))}
            </TableBody>
          </Table>
        </Card>
      </motion.div>
    </>
  )
}

// 部门分析
function DepartmentAnalysis() {
  return (
    <>
      <motion.div variants={item}>
        <Card>
          <CardHeader>
            <CardTitle>部门成本对比</CardTitle>
          </CardHeader>
          <CardContent>
            <div className="h-80">
              <ResponsiveContainer width="100%" height="100%">
                <BarChart data={deptCostData}>
                  <CartesianGrid strokeDasharray="3 3" stroke="#E5E5EA" />
                  <XAxis dataKey="name" axisLine={false} tickLine={false} tick={{ fill: '#8E8E93', fontSize: 12 }} />
                  <YAxis axisLine={false} tickLine={false} tick={{ fill: '#8E8E93', fontSize: 12 }} tickFormatter={(v) => `¥${v/1000}k`} />
                  <Tooltip formatter={(value: number) => formatCurrency(value)} />
                  <Bar dataKey="value" radius={[4, 4, 0, 0]}>
                    {deptCostData.map((entry, index) => (
                      <Cell key={`cell-${index}`} fill={entry.color} />
                    ))}
                  </Bar>
                </BarChart>
              </ResponsiveContainer>
            </div>
          </CardContent>
        </Card>
      </motion.div>

      <motion.div variants={item}>
        <Card className="overflow-hidden">
          <CardHeader>
            <CardTitle>部门详细数据</CardTitle>
          </CardHeader>
          <Table>
            <TableHeader>
              <TableRow hover={false}>
                <TableHead>部门</TableHead>
                <TableHead align="right">成员数</TableHead>
                <TableHead align="right">总成本</TableHead>
                <TableHead align="right">人均成本</TableHead>
                <TableHead align="right">占比</TableHead>
              </TableRow>
            </TableHeader>
            <TableBody>
              {deptCostData.map(dept => {
                const total = deptCostData.reduce((sum, d) => sum + d.value, 0)
                return (
                  <TableRow key={dept.name}>
                    <TableCell>
                      <div className="flex items-center gap-3">
                        <div className="w-3 h-3 rounded-full" style={{ backgroundColor: dept.color }} />
                        <span className="font-medium text-ink-900">{dept.name}</span>
                      </div>
                    </TableCell>
                    <TableCell align="right">{dept.members}</TableCell>
                    <TableCell align="right" className="font-mono">{formatCurrency(dept.value)}</TableCell>
                    <TableCell align="right" className="font-mono">{formatCurrency(Math.floor(dept.value / dept.members))}</TableCell>
                    <TableCell align="right">
                      <Badge variant="neutral" size="sm">
                        {((dept.value / total) * 100).toFixed(1)}%
                      </Badge>
                    </TableCell>
                  </TableRow>
                )
              })}
            </TableBody>
          </Table>
        </Card>
      </motion.div>
    </>
  )
}

// 用户分析
function UserAnalysis() {
  return (
    <motion.div variants={item}>
      <Card className="overflow-hidden">
        <CardHeader>
          <CardTitle>用户使用排行</CardTitle>
        </CardHeader>
        <Table>
          <TableHeader>
            <TableRow hover={false}>
              <TableHead>用户</TableHead>
              <TableHead>部门</TableHead>
              <TableHead align="right">请求数</TableHead>
              <TableHead align="right">Token 用量</TableHead>
              <TableHead align="right">成本</TableHead>
              <TableHead>常用模型</TableHead>
            </TableRow>
          </TableHeader>
          <TableBody>
            {userAnalytics.map((user, idx) => (
              <TableRow key={user.user}>
                <TableCell>
                  <div className="flex items-center gap-3">
                    <div className="w-8 h-8 rounded-full bg-gradient-to-br from-accent-500 to-accent-700 flex items-center justify-center text-white font-bold text-sm">
                      {idx + 1}
                    </div>
                    <span className="font-medium text-ink-900">{user.user}</span>
                  </div>
                </TableCell>
                <TableCell className="text-ink-600">{user.dept}</TableCell>
                <TableCell align="right" className="font-mono">{formatNumber(user.requests)}</TableCell>
                <TableCell align="right" className="font-mono">{formatNumber(user.tokens)}</TableCell>
                <TableCell align="right" className="font-mono">{formatCurrency(user.cost)}</TableCell>
                <TableCell>
                  <Badge variant="neutral" size="sm">{user.topModel}</Badge>
                </TableCell>
              </TableRow>
            ))}
          </TableBody>
        </Table>
      </Card>
    </motion.div>
  )
}

// 时间分析
function TimeAnalysis() {
  return (
    <>
      <motion.div variants={item}>
        <Card>
          <CardHeader>
            <CardTitle>每日使用趋势</CardTitle>
          </CardHeader>
          <CardContent>
            <div className="h-80">
              <ResponsiveContainer width="100%" height="100%">
                <AreaChart data={usageTrendData}>
                  <CartesianGrid strokeDasharray="3 3" stroke="#E5E5EA" />
                  <XAxis dataKey="date" axisLine={false} tickLine={false} tick={{ fill: '#8E8E93', fontSize: 12 }} />
                  <YAxis axisLine={false} tickLine={false} tick={{ fill: '#8E8E93', fontSize: 12 }} />
                  <Tooltip />
                  <Area type="monotone" dataKey="requests" stroke="#007AFF" fill="#007AFF" fillOpacity={0.1} strokeWidth={2} name="请求数" />
                </AreaChart>
              </ResponsiveContainer>
            </div>
          </CardContent>
        </Card>
      </motion.div>

      <motion.div variants={item}>
        <Card>
          <CardHeader>
            <CardTitle>小时分布热力图</CardTitle>
          </CardHeader>
          <CardContent>
            <div className="h-64">
              <ResponsiveContainer width="100%" height="100%">
                <BarChart data={hourlyDistribution}>
                  <CartesianGrid strokeDasharray="3 3" stroke="#E5E5EA" />
                  <XAxis dataKey="hour" axisLine={false} tickLine={false} tick={{ fill: '#8E8E93', fontSize: 10 }} />
                  <YAxis axisLine={false} tickLine={false} tick={{ fill: '#8E8E93', fontSize: 12 }} />
                  <Tooltip formatter={(value: number) => formatNumber(value)} />
                  <Bar dataKey="requests" fill="#007AFF" radius={[2, 2, 0, 0]} />
                </BarChart>
              </ResponsiveContainer>
            </div>
            <p className="text-sm text-ink-500 mt-4 text-center">
              工作时间 (9:00-18:00) 请求量明显较高
            </p>
          </CardContent>
        </Card>
      </motion.div>
    </>
  )
}

// Endpoint 分析
function EndpointAnalysis() {
  return (
    <motion.div variants={item}>
      <Card className="p-6">
        <h3 className="font-semibold text-ink-900 mb-4">Endpoint 性能分析</h3>
        <p className="text-ink-500">按 Endpoint 查看性能指标，包括请求数、延迟、错误率等</p>
        <div className="mt-6 text-center py-12 bg-ink-50 rounded-lg">
          <Server size={48} className="mx-auto text-ink-300 mb-4" />
          <p className="text-ink-500">选择 Endpoint 开始分析</p>
        </div>
      </Card>
    </motion.div>
  )
}

// 成本优化
function CostOptimization() {
  return (
    <motion.div variants={item}>
      <Card className="p-6">
        <h3 className="font-semibold text-ink-900 mb-4">成本优化建议</h3>
        <div className="space-y-4">
          <div className="p-4 bg-success-500/5 rounded-lg border border-success-500/20">
            <div className="flex items-start justify-between">
              <div>
                <h4 className="font-medium text-ink-900">切换简单查询到更经济的模型</h4>
                <p className="text-sm text-ink-600 mt-1">
                  35% 的简单查询可以使用 GPT-3.5 或 DeepSeek，预计每月节省 ¥12,000
                </p>
              </div>
              <Badge variant="success">高优先级</Badge>
            </div>
          </div>

          <div className="p-4 bg-accent-500/5 rounded-lg border border-accent-500/20">
            <div className="flex items-start justify-between">
              <div>
                <h4 className="font-medium text-ink-900">优化 Token 使用</h4>
                <p className="text-sm text-ink-600 mt-1">
                  通过压缩 System Prompt 和优化输入格式，可减少 15% 的 Token 消耗
                </p>
              </div>
              <Badge variant="info">中优先级</Badge>
            </div>
          </div>

          <div className="p-4 bg-ink-50 rounded-lg border border-ink-200">
            <div className="flex items-start justify-between">
              <div>
                <h4 className="font-medium text-ink-900">启用缓存</h4>
                <p className="text-sm text-ink-600 mt-1">
                  对重复查询启用语义缓存，预计可减少 20% 的 API 调用
                </p>
              </div>
              <Badge variant="neutral">建议</Badge>
            </div>
          </div>
        </div>
      </Card>
    </motion.div>
  )
}
