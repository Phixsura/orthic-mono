import React, { useState, useEffect } from 'react'
import { motion } from 'framer-motion'
import {
  Activity,
  Zap,
  Clock,
  Server,
  AlertTriangle,
  Shield,
  TrendingUp,
  TrendingDown,
  RefreshCw,
  ChevronRight,
  Gauge as GaugeIcon,
  Timer,
  DollarSign,
  Wallet,
  AlertCircle,
  CheckCircle,
  XCircle,
  Key,
  Ban,
  BarChart3,
  PieChart as PieChartIcon,
  ArrowUp,
  ArrowDown,
  Minus,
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
  RadialBarChart,
  RadialBar,
} from 'recharts'
import { Card, CardHeader, CardTitle, CardContent } from '@/components/ui/Card'
import { Badge } from '@/components/ui/Badge'
import { Progress } from '@/components/ui/Progress'
import { PageHeader } from '@/components/layout/PageHeader'
import { Tabs } from '@/components/ui/Tabs'
import { cn, formatNumber, formatCurrency } from '@/lib/utils'
import { useTheme } from '@/contexts/ThemeContext'
import {
  realtimeMetrics,
  trafficDistribution,
  hourlyRequestTrend,
  peakOffPeakRatio,
  latencyMetrics,
  latencyByProvider,
  latencyHeatmap,
  tokensPerSecond,
  tokenUsage,
  costMetrics,
  costTrend,
  budgetMetrics,
  reliabilityMetrics,
  errorTrend,
  resilienceMetrics,
  rateLimitMetrics,
  securityMetrics,
  timeRangeOptions,
} from '@/lib/dashboardData'

const container = {
  hidden: { opacity: 0 },
  show: {
    opacity: 1,
    transition: { staggerChildren: 0.03 },
  },
}

const item = {
  hidden: { opacity: 0, y: 10 },
  show: { opacity: 1, y: 0 },
}

// Mini Stat Card Component
interface MiniStatProps {
  label: string
  value: string | number
  unit?: string
  trend?: number
  status?: 'ok' | 'warning' | 'critical'
  icon?: React.ReactNode
}

function MiniStat({ label, value, unit, trend, status, icon }: MiniStatProps) {
  const { theme } = useTheme()

  return (
    <div className={cn('p-4 rounded-xl', theme.mode === 'light' ? 'bg-white/60' : 'bg-white/5')}>
      <div className="flex items-center justify-between mb-2">
        <span className={cn('text-xs font-medium', theme.text_tertiary)}>{label}</span>
        {icon && <span className={theme.text_tertiary}>{icon}</span>}
      </div>
      <div className="flex items-baseline gap-1.5">
        <span
          className={cn(
            'text-2xl font-bold',
            status === 'critical' ? 'text-rose-500' : status === 'warning' ? 'text-amber-500' : theme.text_primary
          )}
        >
          {typeof value === 'number' ? formatNumber(value) : value}
        </span>
        {unit && <span className={cn('text-sm', theme.text_tertiary)}>{unit}</span>}
      </div>
      {trend !== undefined && (
        <div
          className={cn(
            'flex items-center gap-1 mt-1.5 text-xs font-medium',
            trend > 0 ? 'text-emerald-500' : trend < 0 ? 'text-rose-500' : theme.text_tertiary
          )}
        >
          {trend > 0 ? <ArrowUp size={12} /> : trend < 0 ? <ArrowDown size={12} /> : <Minus size={12} />}
          {Math.abs(trend)}%
        </div>
      )}
    </div>
  )
}

// Gauge Component for utilization
interface GaugeProps {
  value: number
  max: number
  label: string
  status?: 'ok' | 'warning' | 'critical'
}

function Gauge({ value, max, label, status = 'ok' }: GaugeProps) {
  const { theme } = useTheme()
  const percentage = (value / max) * 100
  const statusColor = status === 'critical' ? '#ef4444' : status === 'warning' ? '#f59e0b' : '#22c55e'

  return (
    <div className="flex flex-col items-center">
      <div className="relative w-20 h-20">
        <svg viewBox="0 0 100 100" className="w-full h-full -rotate-90">
          <circle
            cx="50"
            cy="50"
            r="40"
            fill="none"
            className={theme.mode === 'light' ? 'stroke-zinc-100' : 'stroke-white/10'}
            strokeWidth="8"
          />
          <circle
            cx="50"
            cy="50"
            r="40"
            fill="none"
            stroke={statusColor}
            strokeWidth="8"
            strokeLinecap="round"
            strokeDasharray={`${percentage * 2.51} 251`}
          />
        </svg>
        <div className="absolute inset-0 flex items-center justify-center">
          <span className={cn('text-lg font-bold', theme.text_primary)}>{Math.round(percentage)}%</span>
        </div>
      </div>
      <span className={cn('text-xs mt-2', theme.text_tertiary)}>{label}</span>
    </div>
  )
}

// Section Header Component
function SectionHeader({ title, icon }: { title: string; icon: React.ReactNode }) {
  const { theme } = useTheme()
  return (
    <div className="flex items-center gap-2 mb-4">
      <span className={theme.accent_color}>{icon}</span>
      <h3 className={cn('text-sm font-semibold uppercase tracking-wide', theme.text_secondary)}>{title}</h3>
    </div>
  )
}

export function OperationsDashboard() {
  const { theme } = useTheme()
  const [activeTab, setActiveTab] = useState('overview')
  const [lastUpdate, setLastUpdate] = useState(new Date())

  // Simulate real-time updates
  useEffect(() => {
    const interval = setInterval(() => {
      setLastUpdate(new Date())
    }, 5000)
    return () => clearInterval(interval)
  }, [])

  const tabs = [
    { id: 'overview', label: '全局概览' },
    { id: 'traffic', label: '流量与调用' },
    { id: 'performance', label: '性能与延迟' },
    { id: 'cost', label: '成本与用量' },
    { id: 'reliability', label: '可靠性与错误' },
    { id: 'ratelimit', label: '限流与配额' },
    { id: 'security', label: '安全与审计' },
  ]

  const chartColors = theme.mode === 'light'
    ? ['#3b82f6', '#8b5cf6', '#06b6d4', '#22c55e', '#f59e0b', '#ef4444']
    : ['#60a5fa', '#a78bfa', '#22d3ee', '#4ade80', '#fbbf24', '#f87171']

  const gridStroke = theme.mode === 'light' ? '#e5e7eb' : 'rgba(255,255,255,0.1)'
  const axisColor = theme.mode === 'light' ? '#6b7280' : '#9ca3af'

  const renderOverview = () => (
    <motion.div variants={container} initial="hidden" animate="show" className="space-y-6">
      {/* Real-time Stats Row */}
      <motion.div variants={item}>
        <SectionHeader title="实时概览" icon={<Activity size={16} />} />
        <div className="grid grid-cols-4 gap-4">
          <MiniStat label="QPS" value={realtimeMetrics.qps} unit="req/s" icon={<Zap size={14} />} />
          <MiniStat label="RPM" value={formatNumber(realtimeMetrics.rpm)} icon={<BarChart3 size={14} />} />
          <MiniStat label="活跃连接" value={realtimeMetrics.activeConnections} icon={<Server size={14} />} />
          <MiniStat label="队列深度" value={realtimeMetrics.queueDepth} status={realtimeMetrics.queueDepth > 10 ? 'warning' : 'ok'} icon={<Clock size={14} />} />
        </div>
      </motion.div>

      {/* Performance Overview */}
      <motion.div variants={item}>
        <SectionHeader title="性能指标" icon={<Timer size={16} />} />
        <div className="grid grid-cols-5 gap-4">
          <MiniStat label="P50 延迟" value={latencyMetrics.p50} unit="ms" />
          <MiniStat label="P95 延迟" value={latencyMetrics.p95} unit="ms" status={latencyMetrics.p95 > 1000 ? 'warning' : 'ok'} />
          <MiniStat label="P99 延迟" value={latencyMetrics.p99} unit="ms" status={latencyMetrics.p99 > 2000 ? 'warning' : 'ok'} />
          <MiniStat label="TTFT" value={latencyMetrics.ttft} unit="ms" />
          <MiniStat label="Gateway 开销" value={latencyMetrics.gatewayOverhead} unit="ms" status={latencyMetrics.gatewayOverhead > 5 ? 'warning' : 'ok'} />
        </div>
      </motion.div>

      {/* Charts Row */}
      <motion.div variants={item} className="grid grid-cols-3 gap-4">
        {/* Request Trend */}
        <Card className="col-span-2 p-4">
          <CardHeader>
            <CardTitle>24 小时请求趋势</CardTitle>
          </CardHeader>
          <CardContent>
            <ResponsiveContainer width="100%" height={200}>
              <AreaChart data={hourlyRequestTrend}>
                <defs>
                  <linearGradient id="colorReq" x1="0" y1="0" x2="0" y2="1">
                    <stop offset="5%" stopColor={chartColors[0]} stopOpacity={0.3} />
                    <stop offset="95%" stopColor={chartColors[0]} stopOpacity={0} />
                  </linearGradient>
                </defs>
                <CartesianGrid strokeDasharray="3 3" stroke={gridStroke} />
                <XAxis dataKey="hour" stroke={axisColor} fontSize={11} />
                <YAxis stroke={axisColor} fontSize={11} tickFormatter={(v) => `${(v / 1000).toFixed(0)}k`} />
                <Tooltip
                  contentStyle={{
                    backgroundColor: theme.mode === 'light' ? 'white' : '#18181b',
                    border: 'none',
                    borderRadius: '12px',
                    boxShadow: '0 4px 20px rgba(0,0,0,0.15)',
                  }}
                />
                <Area type="monotone" dataKey="requests" stroke={chartColors[0]} fill="url(#colorReq)" strokeWidth={2} />
              </AreaChart>
            </ResponsiveContainer>
          </CardContent>
        </Card>

        {/* Traffic Distribution */}
        <Card className="p-4">
          <CardHeader>
            <CardTitle>流量分布</CardTitle>
          </CardHeader>
          <CardContent>
            <ResponsiveContainer width="100%" height={200}>
              <PieChart>
                <Pie
                  data={trafficDistribution.byProvider}
                  cx="50%"
                  cy="50%"
                  innerRadius={50}
                  outerRadius={70}
                  paddingAngle={3}
                  dataKey="value"
                >
                  {trafficDistribution.byProvider.map((entry, index) => (
                    <Cell key={`cell-${index}`} fill={chartColors[index % chartColors.length]} />
                  ))}
                </Pie>
                <Tooltip />
                <Legend iconSize={8} wrapperStyle={{ fontSize: '11px' }} />
              </PieChart>
            </ResponsiveContainer>
          </CardContent>
        </Card>
      </motion.div>

      {/* Bottom Stats */}
      <motion.div variants={item} className="grid grid-cols-4 gap-4">
        {/* Success Rate */}
        <Card className="p-4">
          <div className="flex items-center justify-between mb-3">
            <span className={cn('text-sm font-medium', theme.text_secondary)}>成功率</span>
            <Badge variant="success" size="sm">正常</Badge>
          </div>
          <div className="flex items-baseline gap-2">
            <span className={cn('text-3xl font-bold', theme.text_primary)}>{reliabilityMetrics.successRate}%</span>
          </div>
          <Progress value={reliabilityMetrics.successRate} max={100} className="mt-3" variant="success" />
        </Card>

        {/* Cost Today */}
        <Card className="p-4">
          <div className="flex items-center justify-between mb-3">
            <span className={cn('text-sm font-medium', theme.text_secondary)}>今日成本</span>
            <DollarSign size={16} className={theme.text_tertiary} />
          </div>
          <div className="flex items-baseline gap-2">
            <span className={cn('text-3xl font-bold', theme.text_primary)}>¥{formatNumber(costMetrics.today)}</span>
          </div>
          <div className={cn('text-xs mt-2', theme.text_tertiary)}>
            昨日: ¥{formatNumber(costMetrics.yesterday)}
          </div>
        </Card>

        {/* TPM Utilization */}
        <Card className="p-4">
          <div className="flex items-center justify-between mb-3">
            <span className={cn('text-sm font-medium', theme.text_secondary)}>TPM 水位</span>
            <Badge variant={tokenUsage.tpmUtilization > 80 ? 'warning' : 'success'} size="sm">
              {tokenUsage.tpmUtilization > 80 ? '较高' : '正常'}
            </Badge>
          </div>
          <div className="flex items-baseline gap-2">
            <span className={cn('text-3xl font-bold', theme.text_primary)}>{tokenUsage.tpmUtilization}%</span>
          </div>
          <Progress
            value={tokenUsage.tpmUtilization}
            max={100}
            className="mt-3"
            variant={tokenUsage.tpmUtilization > 80 ? 'warning' : 'default'}
          />
        </Card>

        {/* Budget Status */}
        <Card className="p-4">
          <div className="flex items-center justify-between mb-3">
            <span className={cn('text-sm font-medium', theme.text_secondary)}>预算消耗</span>
            <Wallet size={16} className={theme.text_tertiary} />
          </div>
          <div className="flex items-baseline gap-2">
            <span className={cn('text-3xl font-bold', theme.text_primary)}>
              {Math.round((budgetMetrics.spent / budgetMetrics.monthlyBudget) * 100)}%
            </span>
          </div>
          <div className={cn('text-xs mt-2', theme.text_tertiary)}>
            剩余 ¥{formatNumber(budgetMetrics.remaining)}
          </div>
        </Card>
      </motion.div>
    </motion.div>
  )

  const renderTraffic = () => (
    <motion.div variants={container} initial="hidden" animate="show" className="space-y-6">
      {/* Real-time Traffic */}
      <motion.div variants={item}>
        <SectionHeader title="实时流量" icon={<Activity size={16} />} />
        <div className="grid grid-cols-4 gap-4">
          <MiniStat label="QPS (当前)" value={realtimeMetrics.qps} unit="req/s" trend={12} icon={<Zap size={14} />} />
          <MiniStat label="RPM (分钟)" value={formatNumber(realtimeMetrics.rpm)} trend={8} icon={<BarChart3 size={14} />} />
          <MiniStat label="活跃连接" value={realtimeMetrics.activeConnections} icon={<Server size={14} />} />
          <MiniStat label="队列深度" value={realtimeMetrics.queueDepth} status={realtimeMetrics.queueDepth > 10 ? 'warning' : 'ok'} icon={<Clock size={14} />} />
        </div>
      </motion.div>

      {/* QPS Trend */}
      <motion.div variants={item}>
        <Card className="p-4">
          <CardHeader>
            <CardTitle>QPS 实时趋势 (最近60秒)</CardTitle>
          </CardHeader>
          <CardContent>
            <ResponsiveContainer width="100%" height={200}>
              <LineChart data={realtimeMetrics.qpsTrend}>
                <CartesianGrid strokeDasharray="3 3" stroke={gridStroke} />
                <XAxis dataKey="time" stroke={axisColor} fontSize={11} tickFormatter={(v) => `${v}s`} />
                <YAxis stroke={axisColor} fontSize={11} />
                <Tooltip />
                <Line type="monotone" dataKey="value" stroke={chartColors[0]} strokeWidth={2} dot={false} />
              </LineChart>
            </ResponsiveContainer>
          </CardContent>
        </Card>
      </motion.div>

      {/* Traffic Distribution */}
      <motion.div variants={item} className="grid grid-cols-2 gap-4">
        {/* By Endpoint */}
        <Card className="p-4">
          <CardHeader>
            <CardTitle>按 Endpoint 分布</CardTitle>
          </CardHeader>
          <CardContent>
            <ResponsiveContainer width="100%" height={250}>
              <BarChart data={trafficDistribution.byEndpoint} layout="vertical">
                <CartesianGrid strokeDasharray="3 3" stroke={gridStroke} horizontal={false} />
                <XAxis type="number" stroke={axisColor} fontSize={11} />
                <YAxis dataKey="name" type="category" stroke={axisColor} fontSize={11} width={100} />
                <Tooltip />
                <Bar dataKey="value" fill={chartColors[0]} radius={[0, 4, 4, 0]} />
              </BarChart>
            </ResponsiveContainer>
          </CardContent>
        </Card>

        {/* By Provider */}
        <Card className="p-4">
          <CardHeader>
            <CardTitle>按 Provider 分布</CardTitle>
          </CardHeader>
          <CardContent>
            <ResponsiveContainer width="100%" height={250}>
              <PieChart>
                <Pie
                  data={trafficDistribution.byProvider}
                  cx="50%"
                  cy="50%"
                  innerRadius={60}
                  outerRadius={85}
                  paddingAngle={3}
                  dataKey="value"
                  label={({ name, value }) => `${name}: ${value}%`}
                  labelLine={false}
                >
                  {trafficDistribution.byProvider.map((entry, index) => (
                    <Cell key={`cell-${index}`} fill={entry.color} />
                  ))}
                </Pie>
                <Tooltip />
              </PieChart>
            </ResponsiveContainer>
          </CardContent>
        </Card>
      </motion.div>

      {/* Additional Traffic Metrics */}
      <motion.div variants={item} className="grid grid-cols-2 gap-4">
        {/* By Model */}
        <Card className="p-4">
          <CardHeader>
            <CardTitle>按模型分布</CardTitle>
          </CardHeader>
          <CardContent>
            <div className="space-y-3">
              {trafficDistribution.byModel.map((model, idx) => (
                <div key={model.name}>
                  <div className="flex justify-between text-sm mb-1">
                    <span className={theme.text_secondary}>{model.name}</span>
                    <span className={cn('font-medium', theme.text_primary)}>{model.value}%</span>
                  </div>
                  <div className={cn('h-2 rounded-full overflow-hidden', theme.mode === 'light' ? 'bg-zinc-100' : 'bg-white/10')}>
                    <div
                      className="h-full rounded-full transition-all"
                      style={{ width: `${model.value}%`, backgroundColor: model.color }}
                    />
                  </div>
                </div>
              ))}
            </div>
          </CardContent>
        </Card>

        {/* By Tag */}
        <Card className="p-4">
          <CardHeader>
            <CardTitle>按 Tag 分布</CardTitle>
          </CardHeader>
          <CardContent>
            <div className="space-y-3">
              {trafficDistribution.byTag.map((tag) => (
                <div key={tag.name}>
                  <div className="flex justify-between text-sm mb-1">
                    <span className={theme.text_secondary}>{tag.name}</span>
                    <span className={cn('font-medium', theme.text_primary)}>{tag.value}%</span>
                  </div>
                  <div className={cn('h-2 rounded-full overflow-hidden', theme.mode === 'light' ? 'bg-zinc-100' : 'bg-white/10')}>
                    <div
                      className="h-full rounded-full transition-all"
                      style={{ width: `${tag.value}%`, backgroundColor: tag.color }}
                    />
                  </div>
                </div>
              ))}
            </div>
          </CardContent>
        </Card>
      </motion.div>

      {/* Hourly Trend */}
      <motion.div variants={item}>
        <Card className="p-4">
          <CardHeader action={
            <div className={cn('text-xs', theme.text_tertiary)}>
              峰值/低谷比: <span className="font-medium">{peakOffPeakRatio.ratio.toFixed(2)}x</span>
            </div>
          }>
            <CardTitle>24 小时请求趋势</CardTitle>
          </CardHeader>
          <CardContent>
            <ResponsiveContainer width="100%" height={200}>
              <AreaChart data={hourlyRequestTrend}>
                <defs>
                  <linearGradient id="colorHourly" x1="0" y1="0" x2="0" y2="1">
                    <stop offset="5%" stopColor={chartColors[0]} stopOpacity={0.3} />
                    <stop offset="95%" stopColor={chartColors[0]} stopOpacity={0} />
                  </linearGradient>
                </defs>
                <CartesianGrid strokeDasharray="3 3" stroke={gridStroke} />
                <XAxis dataKey="hour" stroke={axisColor} fontSize={11} />
                <YAxis stroke={axisColor} fontSize={11} tickFormatter={(v) => `${(v / 1000).toFixed(0)}k`} />
                <Tooltip />
                <Area type="monotone" dataKey="requests" stroke={chartColors[0]} fill="url(#colorHourly)" strokeWidth={2} />
              </AreaChart>
            </ResponsiveContainer>
          </CardContent>
        </Card>
      </motion.div>
    </motion.div>
  )

  const renderPerformance = () => (
    <motion.div variants={container} initial="hidden" animate="show" className="space-y-6">
      {/* Latency Stats */}
      <motion.div variants={item}>
        <SectionHeader title="响应延迟" icon={<Timer size={16} />} />
        <div className="grid grid-cols-5 gap-4">
          <MiniStat label="P50 延迟" value={latencyMetrics.p50} unit="ms" />
          <MiniStat label="P95 延迟" value={latencyMetrics.p95} unit="ms" status={latencyMetrics.p95 > 1000 ? 'warning' : 'ok'} />
          <MiniStat label="P99 延迟" value={latencyMetrics.p99} unit="ms" status={latencyMetrics.p99 > 2000 ? 'warning' : 'ok'} />
          <MiniStat label="TTFT" value={latencyMetrics.ttft} unit="ms" />
          <MiniStat label="Gateway 开销" value={latencyMetrics.gatewayOverhead} unit="ms" status={latencyMetrics.gatewayOverhead > 5 ? 'warning' : 'ok'} />
        </div>
      </motion.div>

      {/* Provider Latency Comparison */}
      <motion.div variants={item}>
        <Card className="p-4">
          <CardHeader>
            <CardTitle>各 Provider 延迟对比</CardTitle>
          </CardHeader>
          <CardContent>
            <ResponsiveContainer width="100%" height={200}>
              <BarChart data={latencyByProvider}>
                <CartesianGrid strokeDasharray="3 3" stroke={gridStroke} />
                <XAxis dataKey="provider" stroke={axisColor} fontSize={11} />
                <YAxis stroke={axisColor} fontSize={11} />
                <Tooltip />
                <Legend />
                <Bar dataKey="p50" name="P50" fill={chartColors[0]} />
                <Bar dataKey="p95" name="P95" fill={chartColors[1]} />
                <Bar dataKey="p99" name="P99" fill={chartColors[2]} />
              </BarChart>
            </ResponsiveContainer>
          </CardContent>
        </Card>
      </motion.div>

      {/* TPS */}
      <motion.div variants={item}>
        <SectionHeader title="吞吐量" icon={<Zap size={16} />} />
        <div className="grid grid-cols-3 gap-4">
          <MiniStat label="当前 TPS" value={formatNumber(tokensPerSecond.current)} unit="tokens/s" />
          <MiniStat label="平均 TPS" value={formatNumber(tokensPerSecond.avg)} unit="tokens/s" />
          <MiniStat label="峰值 TPS" value={formatNumber(tokensPerSecond.peak)} unit="tokens/s" />
        </div>
      </motion.div>

      {/* TPS Trend */}
      <motion.div variants={item}>
        <Card className="p-4">
          <CardHeader>
            <CardTitle>TPS 实时趋势</CardTitle>
          </CardHeader>
          <CardContent>
            <ResponsiveContainer width="100%" height={200}>
              <LineChart data={tokensPerSecond.trend}>
                <CartesianGrid strokeDasharray="3 3" stroke={gridStroke} />
                <XAxis dataKey="time" stroke={axisColor} fontSize={11} />
                <YAxis stroke={axisColor} fontSize={11} tickFormatter={(v) => `${(v / 1000).toFixed(0)}k`} />
                <Tooltip />
                <Line type="monotone" dataKey="value" stroke={chartColors[1]} strokeWidth={2} dot={false} />
              </LineChart>
            </ResponsiveContainer>
          </CardContent>
        </Card>
      </motion.div>
    </motion.div>
  )

  const renderCost = () => (
    <motion.div variants={container} initial="hidden" animate="show" className="space-y-6">
      {/* Token Usage */}
      <motion.div variants={item}>
        <SectionHeader title="Token 消耗" icon={<Zap size={16} />} />
        <div className="grid grid-cols-4 gap-4">
          <MiniStat label="24h 总消耗" value={formatNumber(tokenUsage.total24h)} unit="tokens" />
          <MiniStat label="输入 Tokens" value={formatNumber(tokenUsage.inputTokens)} />
          <MiniStat label="输出 Tokens" value={formatNumber(tokenUsage.outputTokens)} />
          <MiniStat label="输入/输出比" value={tokenUsage.inputOutputRatio.toFixed(2)} />
        </div>
      </motion.div>

      {/* TPM Gauge */}
      <motion.div variants={item}>
        <Card className="p-4">
          <CardHeader>
            <CardTitle>TPM 使用水位</CardTitle>
          </CardHeader>
          <CardContent>
            <div className="flex items-center justify-between">
              <div className="flex-1">
                <div className="flex items-baseline gap-2 mb-2">
                  <span className={cn('text-3xl font-bold', theme.text_primary)}>{formatNumber(tokenUsage.currentTPM)}</span>
                  <span className={theme.text_tertiary}>/ {formatNumber(tokenUsage.tpmLimit)} TPM</span>
                </div>
                <Progress
                  value={tokenUsage.tpmUtilization}
                  max={100}
                  size="lg"
                  variant={tokenUsage.tpmUtilization > 80 ? 'warning' : 'default'}
                />
              </div>
              <div className="ml-8">
                <Gauge value={tokenUsage.tpmUtilization} max={100} label="使用率" status={tokenUsage.tpmUtilization > 80 ? 'warning' : 'ok'} />
              </div>
            </div>
          </CardContent>
        </Card>
      </motion.div>

      {/* Cost Metrics */}
      <motion.div variants={item}>
        <SectionHeader title="成本追踪" icon={<DollarSign size={16} />} />
        <div className="grid grid-cols-4 gap-4">
          <MiniStat label="实时估算" value={`¥${formatNumber(costMetrics.realtime)}`} />
          <MiniStat label="今日成本" value={`¥${formatNumber(costMetrics.today)}`} trend={6.3} />
          <MiniStat label="昨日成本" value={`¥${formatNumber(costMetrics.yesterday)}`} />
          <MiniStat label="本月累计" value={`¥${formatNumber(costMetrics.mtd)}`} />
        </div>
      </motion.div>

      {/* Cost by Endpoint & Model */}
      <motion.div variants={item} className="grid grid-cols-2 gap-4">
        <Card className="p-4">
          <CardHeader>
            <CardTitle>按 Endpoint 成本分摊</CardTitle>
          </CardHeader>
          <CardContent>
            <div className="space-y-3">
              {costMetrics.byEndpoint.map((ep) => (
                <div key={ep.name}>
                  <div className="flex justify-between text-sm mb-1">
                    <span className={theme.text_secondary}>{ep.name}</span>
                    <span className={cn('font-medium', theme.text_primary)}>¥{formatNumber(ep.cost)}</span>
                  </div>
                  <Progress value={ep.percentage} max={100} size="sm" />
                </div>
              ))}
            </div>
          </CardContent>
        </Card>

        <Card className="p-4">
          <CardHeader>
            <CardTitle>按模型成本分摊</CardTitle>
          </CardHeader>
          <CardContent>
            <ResponsiveContainer width="100%" height={200}>
              <PieChart>
                <Pie
                  data={costMetrics.byModel}
                  cx="50%"
                  cy="50%"
                  innerRadius={50}
                  outerRadius={70}
                  paddingAngle={3}
                  dataKey="cost"
                  label={({ name, percentage }) => `${name}: ${percentage}%`}
                  labelLine={false}
                >
                  {costMetrics.byModel.map((_, index) => (
                    <Cell key={`cell-${index}`} fill={chartColors[index % chartColors.length]} />
                  ))}
                </Pie>
                <Tooltip formatter={(value: number) => `¥${formatNumber(value)}`} />
              </PieChart>
            </ResponsiveContainer>
          </CardContent>
        </Card>
      </motion.div>

      {/* Budget */}
      <motion.div variants={item}>
        <Card className="p-4">
          <CardHeader>
            <CardTitle>预算消耗速率</CardTitle>
          </CardHeader>
          <CardContent>
            <div className="grid grid-cols-4 gap-6">
              <div>
                <div className={cn('text-sm mb-1', theme.text_tertiary)}>月度预算</div>
                <div className={cn('text-2xl font-bold', theme.text_primary)}>¥{formatNumber(budgetMetrics.monthlyBudget)}</div>
              </div>
              <div>
                <div className={cn('text-sm mb-1', theme.text_tertiary)}>已使用</div>
                <div className={cn('text-2xl font-bold', theme.text_primary)}>¥{formatNumber(budgetMetrics.spent)}</div>
              </div>
              <div>
                <div className={cn('text-sm mb-1', theme.text_tertiary)}>日均消耗</div>
                <div className={cn('text-2xl font-bold', theme.text_primary)}>¥{formatNumber(budgetMetrics.burnRate)}</div>
              </div>
              <div>
                <div className={cn('text-sm mb-1', theme.text_tertiary)}>预计用完</div>
                <div className={cn('text-2xl font-bold', budgetMetrics.onTrack ? 'text-emerald-500' : 'text-rose-500')}>
                  {budgetMetrics.projectedEnd}
                </div>
              </div>
            </div>
            <Progress
              value={(budgetMetrics.spent / budgetMetrics.monthlyBudget) * 100}
              max={100}
              size="lg"
              className="mt-4"
              variant={(budgetMetrics.spent / budgetMetrics.monthlyBudget) > 0.8 ? 'warning' : 'default'}
            />
          </CardContent>
        </Card>
      </motion.div>
    </motion.div>
  )

  const renderReliability = () => (
    <motion.div variants={container} initial="hidden" animate="show" className="space-y-6">
      {/* Success Rate */}
      <motion.div variants={item}>
        <SectionHeader title="成功率" icon={<CheckCircle size={16} />} />
        <div className="grid grid-cols-4 gap-4">
          <Card className="p-4">
            <div className="flex items-center justify-between mb-3">
              <span className={cn('text-sm font-medium', theme.text_secondary)}>总体成功率</span>
              <Badge variant="success">正常</Badge>
            </div>
            <div className={cn('text-3xl font-bold', theme.text_primary)}>{reliabilityMetrics.successRate}%</div>
            <Progress value={reliabilityMetrics.successRate} max={100} className="mt-3" variant="success" />
          </Card>
          <MiniStat label="总请求" value={formatNumber(reliabilityMetrics.totalRequests)} />
          <MiniStat label="成功请求" value={formatNumber(reliabilityMetrics.successCount)} />
          <MiniStat label="失败请求" value={reliabilityMetrics.errorCount} status={reliabilityMetrics.errorCount > 500 ? 'warning' : 'ok'} />
        </div>
      </motion.div>

      {/* Error Distribution */}
      <motion.div variants={item} className="grid grid-cols-2 gap-4">
        <Card className="p-4">
          <CardHeader>
            <CardTitle>错误类型分布</CardTitle>
          </CardHeader>
          <CardContent>
            <ResponsiveContainer width="100%" height={200}>
              <PieChart>
                <Pie
                  data={reliabilityMetrics.errorsByType}
                  cx="50%"
                  cy="50%"
                  innerRadius={50}
                  outerRadius={70}
                  paddingAngle={3}
                  dataKey="count"
                >
                  {reliabilityMetrics.errorsByType.map((entry) => (
                    <Cell key={entry.type} fill={entry.color} />
                  ))}
                </Pie>
                <Tooltip />
                <Legend />
              </PieChart>
            </ResponsiveContainer>
          </CardContent>
        </Card>

        <Card className="p-4">
          <CardHeader>
            <CardTitle>各 Provider 错误率</CardTitle>
          </CardHeader>
          <CardContent>
            <div className="space-y-4">
              {reliabilityMetrics.errorsByProvider.map((provider) => (
                <div key={provider.provider}>
                  <div className="flex justify-between text-sm mb-1">
                    <span className={theme.text_secondary}>{provider.provider}</span>
                    <span className={cn('font-medium', provider.errorRate > 0.3 ? 'text-amber-500' : 'text-emerald-500')}>
                      {provider.errorRate}%
                    </span>
                  </div>
                  <Progress
                    value={provider.errorRate}
                    max={1}
                    size="sm"
                    variant={provider.errorRate > 0.3 ? 'warning' : 'success'}
                  />
                </div>
              ))}
            </div>
          </CardContent>
        </Card>
      </motion.div>

      {/* Error Codes */}
      <motion.div variants={item}>
        <Card className="p-4">
          <CardHeader>
            <CardTitle>错误码分布</CardTitle>
          </CardHeader>
          <CardContent>
            <div className="grid grid-cols-6 gap-3">
              {reliabilityMetrics.errorsByCode.map((err) => (
                <div key={err.code} className={cn('p-3 rounded-lg text-center', theme.mode === 'light' ? 'bg-zinc-50' : 'bg-white/5')}>
                  <div className={cn('text-lg font-bold', theme.text_primary)}>{err.code}</div>
                  <div className={cn('text-xs', theme.text_tertiary)}>{err.label}</div>
                  <div className={cn('text-sm font-medium mt-1', theme.text_secondary)}>{err.count}</div>
                  <div className={cn('text-xs', err.trend > 0 ? 'text-rose-500' : 'text-emerald-500')}>
                    {err.trend > 0 ? '+' : ''}{err.trend}%
                  </div>
                </div>
              ))}
            </div>
          </CardContent>
        </Card>
      </motion.div>

      {/* Resilience */}
      <motion.div variants={item}>
        <SectionHeader title="容错机制" icon={<Shield size={16} />} />
        <div className="grid grid-cols-4 gap-4">
          <MiniStat label="回退触发次数" value={resilienceMetrics.fallbackTriggers} />
          <MiniStat label="回退成功率" value={`${resilienceMetrics.fallbackSuccessRate}%`} />
          <MiniStat label="重试次数" value={resilienceMetrics.retryCount} />
          <MiniStat label="重试成功率" value={`${resilienceMetrics.retrySuccessRate}%`} />
        </div>
      </motion.div>

      {/* Circuit Breakers */}
      <motion.div variants={item}>
        <Card className="p-4">
          <CardHeader>
            <CardTitle>熔断器状态</CardTitle>
          </CardHeader>
          <CardContent>
            <div className="grid grid-cols-3 gap-4">
              {resilienceMetrics.circuitBreakers.map((cb) => (
                <div key={cb.provider} className={cn('p-4 rounded-lg', theme.mode === 'light' ? 'bg-zinc-50' : 'bg-white/5')}>
                  <div className="flex items-center justify-between mb-3">
                    <span className={cn('font-medium', theme.text_primary)}>{cb.provider}</span>
                    <Badge
                      variant={cb.status === 'closed' ? 'success' : cb.status === 'half-open' ? 'warning' : 'danger'}
                      size="sm"
                    >
                      {cb.status === 'closed' ? '正常' : cb.status === 'half-open' ? '半开' : '熔断'}
                    </Badge>
                  </div>
                  <div className="flex items-center justify-between">
                    <span className={cn('text-sm', theme.text_tertiary)}>健康度</span>
                    <span className={cn('font-medium', cb.health > 90 ? 'text-emerald-500' : 'text-amber-500')}>
                      {cb.health}%
                    </span>
                  </div>
                  {cb.lastTrip && (
                    <div className={cn('text-xs mt-2', theme.text_tertiary)}>
                      上次触发: {cb.lastTrip}
                    </div>
                  )}
                </div>
              ))}
            </div>
          </CardContent>
        </Card>
      </motion.div>
    </motion.div>
  )

  const renderRateLimit = () => (
    <motion.div variants={container} initial="hidden" animate="show" className="space-y-6">
      {/* Rate Limit Utilization */}
      <motion.div variants={item}>
        <SectionHeader title="限流水位" icon={<GaugeIcon size={16} />} />
        <Card className="p-4">
          <div className="space-y-4">
            {rateLimitMetrics.utilizationByEndpoint.map((ep) => (
              <div key={ep.endpoint} className="grid grid-cols-3 gap-4 items-center">
                <span className={cn('font-medium', theme.text_primary)}>{ep.endpoint}</span>
                <div>
                  <div className="flex justify-between text-xs mb-1">
                    <span className={theme.text_tertiary}>RPM</span>
                    <span className={ep.rpm > 80 ? 'text-amber-500' : theme.text_secondary}>{ep.rpm}%</span>
                  </div>
                  <Progress value={ep.rpm} max={100} size="sm" variant={ep.rpm > 80 ? 'warning' : 'default'} />
                </div>
                <div>
                  <div className="flex justify-between text-xs mb-1">
                    <span className={theme.text_tertiary}>TPM</span>
                    <span className={ep.tpm > 80 ? 'text-amber-500' : theme.text_secondary}>{ep.tpm}%</span>
                  </div>
                  <Progress value={ep.tpm} max={100} size="sm" variant={ep.tpm > 80 ? 'warning' : 'default'} />
                </div>
              </div>
            ))}
          </div>
        </Card>
      </motion.div>

      {/* 429 Rejections */}
      <motion.div variants={item} className="grid grid-cols-2 gap-4">
        <Card className="p-4">
          <CardHeader>
            <CardTitle>429 拒绝请求数 (24h)</CardTitle>
          </CardHeader>
          <CardContent>
            <div className={cn('text-3xl font-bold mb-4', rateLimitMetrics.rejections24h > 100 ? 'text-amber-500' : theme.text_primary)}>
              {rateLimitMetrics.rejections24h}
            </div>
            <ResponsiveContainer width="100%" height={150}>
              <AreaChart data={rateLimitMetrics.rejectionsTrend}>
                <defs>
                  <linearGradient id="colorRej" x1="0" y1="0" x2="0" y2="1">
                    <stop offset="5%" stopColor="#f59e0b" stopOpacity={0.3} />
                    <stop offset="95%" stopColor="#f59e0b" stopOpacity={0} />
                  </linearGradient>
                </defs>
                <CartesianGrid strokeDasharray="3 3" stroke={gridStroke} />
                <XAxis dataKey="hour" stroke={axisColor} fontSize={10} />
                <YAxis stroke={axisColor} fontSize={10} />
                <Tooltip />
                <Area type="monotone" dataKey="count" stroke="#f59e0b" fill="url(#colorRej)" strokeWidth={2} />
              </AreaChart>
            </ResponsiveContainer>
          </CardContent>
        </Card>

        <Card className="p-4">
          <CardHeader>
            <CardTitle>配额剩余</CardTitle>
          </CardHeader>
          <CardContent>
            <div className="space-y-4">
              {rateLimitMetrics.quotaRemaining.map((ep) => (
                <div key={ep.endpoint}>
                  <div className="flex justify-between text-sm mb-1">
                    <span className={theme.text_secondary}>{ep.endpoint}</span>
                    <span className={cn('text-xs', theme.text_tertiary)}>重置: {ep.resetIn}</span>
                  </div>
                  <div className="flex items-center gap-2">
                    <Progress
                      value={ep.remaining}
                      max={ep.total}
                      className="flex-1"
                      variant={(ep.remaining / ep.total) < 0.2 ? 'warning' : 'default'}
                    />
                    <span className={cn('text-sm font-medium', theme.text_primary)}>
                      {formatNumber(ep.remaining)}
                    </span>
                  </div>
                </div>
              ))}
            </div>
          </CardContent>
        </Card>
      </motion.div>

      {/* Headroom */}
      <motion.div variants={item}>
        <Card className="p-4">
          <CardHeader>
            <CardTitle>限流余量预警</CardTitle>
          </CardHeader>
          <CardContent>
            <div className="grid grid-cols-2 gap-6">
              <div>
                <div className="flex items-center justify-between mb-2">
                  <span className={theme.text_secondary}>RPM 余量</span>
                  <Badge variant={rateLimitMetrics.headroom.rpm.status === 'warning' ? 'warning' : 'success'} size="sm">
                    {rateLimitMetrics.headroom.rpm.status === 'warning' ? '警告' : '正常'}
                  </Badge>
                </div>
                <div className={cn('text-2xl font-bold', theme.text_primary)}>
                  {rateLimitMetrics.headroom.rpm.headroom} <span className="text-base font-normal">剩余</span>
                </div>
                <Progress
                  value={rateLimitMetrics.headroom.rpm.current}
                  max={rateLimitMetrics.headroom.rpm.limit}
                  className="mt-2"
                  variant={rateLimitMetrics.headroom.rpm.status === 'warning' ? 'warning' : 'default'}
                />
              </div>
              <div>
                <div className="flex items-center justify-between mb-2">
                  <span className={theme.text_secondary}>TPM 余量</span>
                  <Badge variant={rateLimitMetrics.headroom.tpm.status === 'warning' ? 'warning' : 'success'} size="sm">
                    {rateLimitMetrics.headroom.tpm.status === 'warning' ? '警告' : '正常'}
                  </Badge>
                </div>
                <div className={cn('text-2xl font-bold', theme.text_primary)}>
                  {formatNumber(rateLimitMetrics.headroom.tpm.headroom)} <span className="text-base font-normal">剩余</span>
                </div>
                <Progress
                  value={rateLimitMetrics.headroom.tpm.current}
                  max={rateLimitMetrics.headroom.tpm.limit}
                  className="mt-2"
                  variant={rateLimitMetrics.headroom.tpm.status === 'warning' ? 'warning' : 'default'}
                />
              </div>
            </div>
          </CardContent>
        </Card>
      </motion.div>
    </motion.div>
  )

  const renderSecurity = () => (
    <motion.div variants={container} initial="hidden" animate="show" className="space-y-6">
      {/* API Key Usage */}
      <motion.div variants={item}>
        <SectionHeader title="API Key 调用量" icon={<Key size={16} />} />
        <Card className="p-4">
          <div className="space-y-3">
            {securityMetrics.requestsByApiKey.map((key) => (
              <div key={key.key} className="flex items-center justify-between py-2">
                <div className="flex items-center gap-3">
                  <div className={cn('w-2 h-2 rounded-full', key.anomaly ? 'bg-rose-500 animate-pulse' : 'bg-emerald-500')} />
                  <div>
                    <div className={cn('font-medium', theme.text_primary)}>{key.name}</div>
                    <div className={cn('text-xs font-mono', theme.text_tertiary)}>{key.key}</div>
                  </div>
                </div>
                <div className="flex items-center gap-4">
                  <span className={cn('font-medium', theme.text_primary)}>{formatNumber(key.requests)}</span>
                  {key.anomaly && (
                    <Badge variant="danger" size="sm">
                      <AlertTriangle size={12} className="mr-1" />
                      异常
                    </Badge>
                  )}
                </div>
              </div>
            ))}
          </div>
        </Card>
      </motion.div>

      {/* Unauthorized Attempts */}
      <motion.div variants={item} className="grid grid-cols-2 gap-4">
        <Card className="p-4">
          <CardHeader>
            <CardTitle>401/403 失败认证</CardTitle>
          </CardHeader>
          <CardContent>
            <div className={cn('text-3xl font-bold mb-4', securityMetrics.unauthorizedAttempts.total24h > 50 ? 'text-amber-500' : theme.text_primary)}>
              {securityMetrics.unauthorizedAttempts.total24h}
              <span className={cn('text-base font-normal ml-2', theme.text_tertiary)}>次 / 24h</span>
            </div>
            <ResponsiveContainer width="100%" height={150}>
              <AreaChart data={securityMetrics.unauthorizedAttempts.trend}>
                <defs>
                  <linearGradient id="colorAuth" x1="0" y1="0" x2="0" y2="1">
                    <stop offset="5%" stopColor="#ef4444" stopOpacity={0.3} />
                    <stop offset="95%" stopColor="#ef4444" stopOpacity={0} />
                  </linearGradient>
                </defs>
                <CartesianGrid strokeDasharray="3 3" stroke={gridStroke} />
                <XAxis dataKey="hour" stroke={axisColor} fontSize={10} />
                <YAxis stroke={axisColor} fontSize={10} />
                <Tooltip />
                <Area type="monotone" dataKey="count" stroke="#ef4444" fill="url(#colorAuth)" strokeWidth={2} />
              </AreaChart>
            </ResponsiveContainer>
          </CardContent>
        </Card>

        <Card className="p-4">
          <CardHeader>
            <CardTitle>可疑 IP 地址</CardTitle>
          </CardHeader>
          <CardContent>
            <div className="space-y-3">
              {securityMetrics.unauthorizedAttempts.topIPs.map((ip) => (
                <div key={ip.ip} className="flex items-center justify-between py-2">
                  <div className="flex items-center gap-3">
                    {ip.blocked ? (
                      <Ban size={16} className="text-rose-500" />
                    ) : (
                      <AlertCircle size={16} className="text-amber-500" />
                    )}
                    <span className={cn('font-mono', theme.text_primary)}>{ip.ip}</span>
                  </div>
                  <div className="flex items-center gap-3">
                    <span className={theme.text_secondary}>{ip.attempts} 次</span>
                    {ip.blocked && <Badge variant="danger" size="sm">已封禁</Badge>}
                  </div>
                </div>
              ))}
            </div>
          </CardContent>
        </Card>
      </motion.div>
    </motion.div>
  )

  const renderContent = () => {
    switch (activeTab) {
      case 'overview':
        return renderOverview()
      case 'traffic':
        return renderTraffic()
      case 'performance':
        return renderPerformance()
      case 'cost':
        return renderCost()
      case 'reliability':
        return renderReliability()
      case 'ratelimit':
        return renderRateLimit()
      case 'security':
        return renderSecurity()
      default:
        return renderOverview()
    }
  }

  return (
    <div>
      <PageHeader
        title="运营仪表盘"
        description="Airlock Gateway 实时运营监控 - 40+ 核心指标"
        action={
          <div className="flex items-center gap-3">
            <span className={cn('text-xs', theme.text_tertiary)}>
              最后更新: {lastUpdate.toLocaleTimeString()}
            </span>
            <button
              className={cn('p-2 rounded-lg transition-colors', theme.sidebar_item_hover)}
              onClick={() => setLastUpdate(new Date())}
            >
              <RefreshCw size={16} className={theme.text_secondary} />
            </button>
          </div>
        }
        tabs={
          <Tabs tabs={tabs} activeTab={activeTab} onChange={setActiveTab} className="mt-4" />
        }
      />

      {renderContent()}
    </div>
  )
}
