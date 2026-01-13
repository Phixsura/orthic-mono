import React from 'react'
import { motion } from 'framer-motion'
import {
  Activity,
  Zap,
  CreditCard,
  Users,
  TrendingUp,
  ArrowUpRight,
  ArrowDownRight,
} from 'lucide-react'
import {
  AreaChart,
  Area,
  XAxis,
  YAxis,
  CartesianGrid,
  Tooltip,
  ResponsiveContainer,
  PieChart,
  Pie,
  Cell,
  Legend,
} from 'recharts'
import { Card, CardContent, CardHeader, CardTitle } from '@/components/ui/Card'
import { Badge } from '@/components/ui/Badge'
import { Progress, CircularProgress } from '@/components/ui/Progress'
import { PageHeader } from '@/components/layout/PageHeader'
import { formatNumber, formatCurrency } from '@/lib/utils'
import {
  usageTrendData,
  deptCostData,
  modelUsageData,
  overviewStats,
  annualBudget,
} from '@/lib/mockData'

const container = {
  hidden: { opacity: 0 },
  show: {
    opacity: 1,
    transition: { staggerChildren: 0.1 },
  },
}

const item = {
  hidden: { opacity: 0, y: 20 },
  show: { opacity: 1, y: 0 },
}

interface StatCardProps {
  title: string
  value: string
  trend: number
  subtitle: string
  icon: React.ReactNode
  color: string
}

function StatCard({ title, value, trend, subtitle, icon, color }: StatCardProps) {
  const isPositive = trend >= 0

  return (
    <motion.div variants={item}>
      <Card className="p-6 h-full">
        <div className="flex items-start justify-between">
          <div className="flex-1">
            <p className="text-sm font-medium text-ink-500">{title}</p>
            <p className="mt-2 text-3xl font-bold text-ink-900 tracking-tight">{value}</p>
            <div className="mt-3 flex items-center gap-2">
              <span
                className={`inline-flex items-center gap-0.5 text-sm font-medium ${
                  isPositive ? 'text-success-500' : 'text-error-500'
                }`}
              >
                {isPositive ? <ArrowUpRight size={16} /> : <ArrowDownRight size={16} />}
                {Math.abs(trend)}%
              </span>
              <span className="text-xs text-ink-400">{subtitle}</span>
            </div>
          </div>
          <div className={`p-3 rounded-lg ${color}`}>{icon}</div>
        </div>
      </Card>
    </motion.div>
  )
}

export function Overview() {
  const budgetPercentage = (annualBudget.used / annualBudget.total) * 100

  return (
    <div>
      <PageHeader
        title="概览"
        description="查看平台使用情况和关键指标"
        action={
          <div className="flex items-center gap-2 bg-white px-4 py-2 rounded-lg border border-ink-200 shadow-sm">
            <span className="text-sm text-ink-600">本月</span>
            <span className="text-ink-300">|</span>
            <span className="text-sm font-medium text-ink-900">2024年1月</span>
          </div>
        }
      />

      <motion.div variants={container} initial="hidden" animate="show" className="space-y-6">
        {/* Stats Grid */}
        <div className="grid grid-cols-1 md:grid-cols-2 lg:grid-cols-4 gap-6">
          <StatCard
            title="本月请求"
            value={formatNumber(overviewStats.requests.value)}
            trend={overviewStats.requests.trend}
            subtitle={`日均 ${formatNumber(overviewStats.requests.daily)}`}
            icon={<Activity size={20} className="text-accent-500" />}
            color="bg-accent-500/10"
          />
          <StatCard
            title="Token 消耗"
            value={formatNumber(overviewStats.tokens.value)}
            trend={overviewStats.tokens.trend}
            subtitle={`日均 ${formatNumber(overviewStats.tokens.daily)}`}
            icon={<Zap size={20} className="text-accent-600" />}
            color="bg-accent-600/10"
          />
          <StatCard
            title="本月成本"
            value={formatCurrency(overviewStats.cost.value)}
            trend={overviewStats.cost.trend}
            subtitle={`日均 ${formatCurrency(overviewStats.cost.daily)}`}
            icon={<CreditCard size={20} className="text-success-500" />}
            color="bg-success-500/10"
          />
          <StatCard
            title="活跃用户"
            value={`${overviewStats.users.active} / ${overviewStats.users.total}`}
            trend={((overviewStats.users.weeklyNew / overviewStats.users.active) * 100)}
            subtitle={`本周新增 ${overviewStats.users.weeklyNew}`}
            icon={<Users size={20} className="text-warning-500" />}
            color="bg-warning-500/10"
          />
        </div>

        {/* Charts Row */}
        <div className="grid grid-cols-1 lg:grid-cols-3 gap-6">
          {/* Usage Trend Chart */}
          <motion.div variants={item} className="lg:col-span-2">
            <Card>
              <CardHeader
                action={
                  <div className="flex items-center gap-4 text-xs">
                    <div className="flex items-center gap-2">
                      <div className="w-2 h-2 rounded-full bg-accent-500" />
                      <span className="text-ink-500">请求数</span>
                    </div>
                    <div className="flex items-center gap-2">
                      <div className="w-2 h-2 rounded-full bg-success-500" />
                      <span className="text-ink-500">成本</span>
                    </div>
                  </div>
                }
              >
                <CardTitle>用量与成本趋势</CardTitle>
              </CardHeader>
              <CardContent>
                <div className="h-72">
                  <ResponsiveContainer width="100%" height="100%">
                    <AreaChart data={usageTrendData}>
                      <defs>
                        <linearGradient id="colorRequests" x1="0" y1="0" x2="0" y2="1">
                          <stop offset="5%" stopColor="#007AFF" stopOpacity={0.15} />
                          <stop offset="95%" stopColor="#007AFF" stopOpacity={0} />
                        </linearGradient>
                        <linearGradient id="colorCost" x1="0" y1="0" x2="0" y2="1">
                          <stop offset="5%" stopColor="#34C759" stopOpacity={0.15} />
                          <stop offset="95%" stopColor="#34C759" stopOpacity={0} />
                        </linearGradient>
                      </defs>
                      <CartesianGrid strokeDasharray="3 3" vertical={false} stroke="#E5E5EA" />
                      <XAxis
                        dataKey="day"
                        axisLine={false}
                        tickLine={false}
                        tick={{ fill: '#8E8E93', fontSize: 12 }}
                      />
                      <YAxis
                        yAxisId="left"
                        axisLine={false}
                        tickLine={false}
                        tick={{ fill: '#8E8E93', fontSize: 12 }}
                        tickFormatter={(v) => `${(v / 1000).toFixed(0)}k`}
                      />
                      <YAxis
                        yAxisId="right"
                        orientation="right"
                        axisLine={false}
                        tickLine={false}
                        tick={{ fill: '#8E8E93', fontSize: 12 }}
                        tickFormatter={(v) => `¥${(v / 1000).toFixed(0)}k`}
                      />
                      <Tooltip
                        contentStyle={{
                          borderRadius: '12px',
                          border: 'none',
                          boxShadow: '0 4px 12px rgba(0,0,0,0.1)',
                          padding: '12px',
                        }}
                        formatter={(value: number, name: string) => [
                          name === 'requests'
                            ? formatNumber(value)
                            : formatCurrency(value),
                          name === 'requests' ? '请求数' : '成本',
                        ]}
                      />
                      <Area
                        yAxisId="left"
                        type="monotone"
                        dataKey="requests"
                        stroke="#007AFF"
                        strokeWidth={2}
                        fillOpacity={1}
                        fill="url(#colorRequests)"
                      />
                      <Area
                        yAxisId="right"
                        type="monotone"
                        dataKey="cost"
                        stroke="#34C759"
                        strokeWidth={2}
                        fillOpacity={1}
                        fill="url(#colorCost)"
                      />
                    </AreaChart>
                  </ResponsiveContainer>
                </div>
              </CardContent>
            </Card>
          </motion.div>

          {/* Side Cards */}
          <div className="flex flex-col gap-6">
            {/* Department Cost */}
            <motion.div variants={item} className="flex-1">
              <Card className="h-full">
                <CardHeader>
                  <CardTitle>部门成本 TOP 5</CardTitle>
                </CardHeader>
                <CardContent>
                  <div className="space-y-4">
                    {deptCostData.slice(0, 5).map((dept, idx) => (
                      <div key={dept.name}>
                        <div className="flex justify-between text-sm mb-1.5">
                          <span className="text-ink-700">{dept.name}</span>
                          <span className="font-semibold text-ink-900">
                            {formatCurrency(dept.value)}
                          </span>
                        </div>
                        <Progress
                          value={dept.value}
                          max={100000}
                          size="sm"
                          variant={idx === 0 ? 'warning' : 'default'}
                        />
                      </div>
                    ))}
                  </div>
                </CardContent>
              </Card>
            </motion.div>

            {/* Model Usage */}
            <motion.div variants={item} className="flex-1">
              <Card className="h-full">
                <CardHeader>
                  <CardTitle>模型使用分布</CardTitle>
                </CardHeader>
                <CardContent>
                  <div className="h-48">
                    <ResponsiveContainer width="100%" height="100%">
                      <PieChart>
                        <Pie
                          data={modelUsageData}
                          innerRadius={50}
                          outerRadius={70}
                          paddingAngle={3}
                          dataKey="value"
                        >
                          {modelUsageData.map((entry, index) => (
                            <Cell key={`cell-${index}`} fill={entry.color} />
                          ))}
                        </Pie>
                        <Tooltip
                          formatter={(value: number) => [`${value}%`, '占比']}
                          contentStyle={{
                            borderRadius: '8px',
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
                </CardContent>
              </Card>
            </motion.div>
          </div>
        </div>

        {/* Annual Budget Card */}
        <motion.div variants={item}>
          <Card className="p-6">
            <div className="flex items-center justify-between mb-6">
              <div>
                <h3 className="text-lg font-semibold text-ink-900">2024 年度预算概览</h3>
                <p className="text-sm text-ink-500 mt-0.5">已过去 1/12 个月</p>
              </div>
              <Badge variant="success">预算内</Badge>
            </div>

            <div className="grid grid-cols-1 md:grid-cols-4 gap-6 mb-6">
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
                <p className="mt-1 text-lg font-semibold text-ink-900">
                  {formatCurrency(annualBudget.projected)}
                </p>
                <p className="text-xs text-success-500 mt-0.5">预算内 ✓</p>
              </div>
            </div>

            <div>
              <div className="flex justify-between text-sm mb-2">
                <span className="text-ink-500">进度</span>
                <span className="font-medium text-ink-900">
                  {budgetPercentage.toFixed(1)}%
                </span>
              </div>
              <Progress
                value={budgetPercentage}
                max={100}
                size="lg"
                variant={budgetPercentage > 80 ? 'warning' : 'default'}
              />
              <div className="flex justify-between mt-2 text-xs text-ink-400">
                <span>1月</span>
                <span>12月</span>
              </div>
            </div>
          </Card>
        </motion.div>
      </motion.div>
    </div>
  )
}
