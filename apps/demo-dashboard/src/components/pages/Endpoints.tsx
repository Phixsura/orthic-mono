import React, { useState, useMemo } from 'react'
import { motion } from 'framer-motion'
import {
  Layers,
  Plus,
  Search,
  Shield,
  Edit2,
  Trash2,
  Settings,
  ChevronDown,
  MoreHorizontal,
  User,
  Building2,
  Crown,
  Briefcase,
  Users,
  Info,
  Lock,
  UserPlus,
  ExternalLink,
} from 'lucide-react'
import { Card } from '@/components/ui/Card'
import { Button } from '@/components/ui/Button'
import { Badge, StatusBadge } from '@/components/ui/Badge'
import { Input } from '@/components/ui/Input'
import { PageHeader } from '@/components/layout/PageHeader'
import { EmptyState } from '@/components/ui/EmptyState'
import { Progress } from '@/components/ui/Progress'
import { CreateEndpointModal } from '@/components/modals/CreateEndpointModal'
import { formatNumber } from '@/lib/utils'
import { endpoints as initialEndpoints } from '@/lib/mockData'
import { useUser, useRoleAccess } from '@/contexts/UserContext'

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

interface EndpointsProps {
  onViewDetail?: (endpointId: string) => void
}

export function Endpoints({ onViewDetail }: EndpointsProps) {
  const { user } = useUser()
  const { isExecutive, isManager } = useRoleAccess()

  const [searchQuery, setSearchQuery] = useState('')
  const [isCreateModalOpen, setIsCreateModalOpen] = useState(false)
  const [endpoints, setEndpoints] = useState(initialEndpoints)

  // 根据角色过滤可见的 Endpoints
  const visibleEndpoints = useMemo(() => {
    if (isExecutive) {
      // 高管：看到所有
      return endpoints
    } else if (isManager) {
      // 部门负责人：看到本部门所有
      return endpoints.filter(ep => ep.dept === user?.dept)
    } else {
      // 员工：只看到被授权的
      return endpoints.filter(ep => ep.authorizedUsers?.includes(user?.email || ''))
    }
  }, [endpoints, user, isExecutive, isManager])

  const filteredEndpoints = visibleEndpoints.filter(
    (ep) =>
      ep.name.toLowerCase().includes(searchQuery.toLowerCase()) ||
      ep.model.toLowerCase().includes(searchQuery.toLowerCase())
  )

  const handleDelete = (id: string) => {
    const epToDelete = endpoints.find(ep => ep.id === id)

    // 权限检查
    if (!isExecutive && !isManager && epToDelete?.creatorId !== user?.email) {
      alert('您只能删除自己创建的 Endpoint')
      return
    }
    if (isManager && !isExecutive && epToDelete?.dept !== user?.dept) {
      alert('您只能删除本部门的 Endpoint')
      return
    }

    if (window.confirm('确定要删除这个 Endpoint 吗？')) {
      setEndpoints((prev) => prev.filter((ep) => ep.id !== id))
    }
  }

  const handleCreated = (endpoint: { name: string }) => {
    const newEndpoint = {
      id: `ep_${Date.now()}`,
      name: endpoint.name,
      model: 'gpt-4-turbo',
      provider: 'OpenAI (平台)',
      providerType: 'platform' as const,
      rpm: 60,
      tpm: 100000,
      pii: 'mask',
      status: 'active' as const,
      requestsMonth: 0,
      tokensMonth: 0,
      creatorId: user?.email || '',
      creatorName: user?.name || '',
      dept: user?.dept || '',
      authorizedUsers: [user?.email || ''],
    }
    setEndpoints((prev) => [newEndpoint, ...prev])
  }

  const getPiiVariant = (pii: string) => {
    switch (pii) {
      case 'mask':
        return 'warning'
      case 'block':
        return 'danger'
      default:
        return 'neutral'
    }
  }

  const getPiiLabel = (pii: string) => {
    switch (pii) {
      case 'mask':
        return '脱敏'
      case 'block':
        return '阻断'
      default:
        return '允许'
    }
  }

  // 获取角色标签
  const getRoleBadge = () => {
    if (isExecutive) {
      return (
        <Badge variant="warning" size="sm">
          <Crown size={12} className="mr-1" />
          全公司
        </Badge>
      )
    } else if (isManager) {
      return (
        <Badge variant="info" size="sm">
          <Briefcase size={12} className="mr-1" />
          {user?.dept}
        </Badge>
      )
    } else {
      return (
        <Badge variant="success" size="sm">
          <Lock size={12} className="mr-1" />
          已授权
        </Badge>
      )
    }
  }

  // 检查是否可以编辑/删除
  const canModify = (ep: typeof endpoints[0]) => {
    if (isExecutive) return true
    if (isManager && ep.dept === user?.dept) return true
    return ep.creatorId === user?.email
  }

  // 检查是否可以授权他人（高管或部门负责人）
  const canAuthorize = (ep: typeof endpoints[0]) => {
    if (isExecutive) return true
    if (isManager && ep.dept === user?.dept) return true
    return false
  }

  return (
    <div>
      <PageHeader
        title="Endpoints"
        description={
          <div className="flex items-center gap-2">
            <span>管理模型端点配置，控制配额和安全策略</span>
            {getRoleBadge()}
          </div>
        }
        action={
          <Button
            icon={<Plus size={18} />}
            onClick={() => setIsCreateModalOpen(true)}
          >
            创建 Endpoint
          </Button>
        }
      />

      {/* Permission Info */}
      {!isExecutive && (
        <div className="mb-6 p-4 bg-accent-500/5 border border-accent-500/20 rounded-lg">
          <div className="flex items-start gap-3">
            <Info size={18} className="text-accent-500 shrink-0 mt-0.5" />
            <div className="text-sm text-ink-600">
              {isManager ? (
                <span>作为部门负责人，您可以查看和管理 <strong>{user?.dept}</strong> 的所有 Endpoints，并可授权给部门成员使用</span>
              ) : (
                <span>您只能查看被授权使用的 Endpoints。您创建的 Endpoint 将自动对部门可见</span>
              )}
            </div>
          </div>
        </div>
      )}

      {/* Search & Filters */}
      <div className="flex items-center gap-4 mb-6">
        <div className="flex-1 max-w-md">
          <Input
            placeholder="搜索 Endpoint..."
            value={searchQuery}
            onChange={(e) => setSearchQuery(e.target.value)}
            icon={<Search size={18} />}
          />
        </div>
        <Button variant="secondary" icon={<ChevronDown size={16} />}>
          Provider 筛选
        </Button>
      </div>

      {/* Endpoints List */}
      {filteredEndpoints.length === 0 ? (
        <Card className="p-8">
          <EmptyState
            icon={<Layers size={24} />}
            title={visibleEndpoints.length === 0 ? "暂无可用 Endpoint" : "无匹配结果"}
            description={visibleEndpoints.length === 0
              ? (isExecutive || isManager ? "创建您的第一个 Endpoint 以开始使用模型服务" : "您尚未被授权使用任何 Endpoint，请联系部门负责人")
              : "尝试其他搜索关键词"
            }
            actionLabel={isExecutive || isManager || visibleEndpoints.length > 0 ? "创建 Endpoint" : undefined}
            onAction={isExecutive || isManager || visibleEndpoints.length > 0 ? () => setIsCreateModalOpen(true) : undefined}
          />
        </Card>
      ) : (
        <motion.div
          variants={container}
          initial="hidden"
          animate="show"
          className="space-y-4"
        >
          {filteredEndpoints.map((ep) => (
            <motion.div key={ep.id} variants={item}>
              <Card
                hover
                className="p-6 group cursor-pointer"
                onClick={() => onViewDetail?.(ep.id)}
              >
                {/* Header */}
                <div className="flex items-start justify-between mb-4">
                  <div className="flex items-center gap-3">
                    <div
                      className={`w-2.5 h-2.5 rounded-full ${
                        ep.status === 'active' ? 'bg-success-500 animate-pulse' : 'bg-ink-300'
                      }`}
                    />
                    <h3 className="text-lg font-semibold text-ink-900 hover:text-accent-500 transition-colors">
                      {ep.name}
                    </h3>
                    <Badge variant="neutral" className="font-mono">
                      {ep.model}
                    </Badge>
                    {/* 员工视图显示授权标记 */}
                    {!isExecutive && !isManager && (
                      <Badge variant="success" size="sm">
                        <Lock size={10} className="mr-1" />
                        已授权
                      </Badge>
                    )}
                  </div>

                  {/* Actions */}
                  <div className="flex items-center gap-1 opacity-0 group-hover:opacity-100 transition-opacity">
                    <button
                      onClick={(e) => {
                        e.stopPropagation()
                        onViewDetail?.(ep.id)
                      }}
                      className="p-2 text-ink-400 hover:text-accent-500 hover:bg-accent-500/5 rounded-lg transition-colors"
                      title="查看详情"
                    >
                      <ExternalLink size={18} />
                    </button>
                    {canModify(ep) && (
                      <>
                        <button
                          onClick={(e) => e.stopPropagation()}
                          className="p-2 text-ink-400 hover:text-accent-500 hover:bg-accent-500/5 rounded-lg transition-colors"
                        >
                          <Settings size={18} />
                        </button>
                        <button
                          onClick={(e) => e.stopPropagation()}
                          className="p-2 text-ink-400 hover:text-warning-500 hover:bg-warning-500/5 rounded-lg transition-colors"
                        >
                          <Edit2 size={18} />
                        </button>
                      </>
                    )}
                    {canAuthorize(ep) && (
                      <button
                        onClick={(e) => e.stopPropagation()}
                        className="p-2 text-ink-400 hover:text-success-500 hover:bg-success-500/5 rounded-lg transition-colors"
                        title="授权用户"
                      >
                        <UserPlus size={18} />
                      </button>
                    )}
                    {canModify(ep) && (
                      <button
                        onClick={(e) => {
                          e.stopPropagation()
                          handleDelete(ep.id)
                        }}
                        className="p-2 text-ink-400 hover:text-error-500 hover:bg-error-500/5 rounded-lg transition-colors"
                      >
                        <Trash2 size={18} />
                      </button>
                    )}
                    <button
                      onClick={(e) => e.stopPropagation()}
                      className="p-2 text-ink-400 hover:text-ink-600 hover:bg-ink-100 rounded-lg transition-colors"
                    >
                      <MoreHorizontal size={18} />
                    </button>
                  </div>
                </div>

                {/* Info Grid */}
                <div className="grid grid-cols-1 md:grid-cols-4 gap-6 mb-4">
                  <div>
                    <p className="text-xs font-medium text-ink-500 uppercase tracking-wide mb-1">
                      Provider
                    </p>
                    <p className="text-sm font-medium text-ink-900">{ep.provider}</p>
                  </div>
                  <div>
                    <p className="text-xs font-medium text-ink-500 uppercase tracking-wide mb-1">
                      配额策略
                    </p>
                    <p className="text-sm font-medium text-ink-900">
                      {ep.rpm} RPM / {formatNumber(ep.tpm)} TPM
                    </p>
                  </div>
                  <div>
                    <p className="text-xs font-medium text-ink-500 uppercase tracking-wide mb-1">
                      本月请求
                    </p>
                    <p className="text-sm font-medium text-ink-900">
                      {formatNumber(ep.requestsMonth)}
                    </p>
                  </div>
                  <div>
                    <p className="text-xs font-medium text-ink-500 uppercase tracking-wide mb-1">
                      本月 Token
                    </p>
                    <p className="text-sm font-medium text-ink-900">
                      {formatNumber(ep.tokensMonth)}
                    </p>
                  </div>
                </div>

                {/* Usage Progress */}
                <div className="mb-4">
                  <div className="flex justify-between text-xs mb-1.5">
                    <span className="text-ink-500">本月用量</span>
                    <span className="text-ink-700">
                      {formatNumber(ep.tokensMonth)} / {formatNumber(ep.tpm * 60 * 24 * 30)} TPM
                    </span>
                  </div>
                  <Progress
                    value={ep.tokensMonth}
                    max={ep.tpm * 60 * 24 * 30}
                    size="sm"
                    variant={ep.tokensMonth / (ep.tpm * 60 * 24 * 30) > 0.8 ? 'warning' : 'default'}
                  />
                </div>

                {/* Footer */}
                <div className="pt-4 border-t border-ink-100 flex items-center justify-between">
                  <div className="flex items-center gap-4">
                    <div className="flex items-center gap-2 text-sm">
                      <Shield size={14} className="text-ink-400" />
                      <span className="text-ink-500">PII:</span>
                      <Badge variant={getPiiVariant(ep.pii) as 'warning' | 'danger' | 'neutral'} size="sm">
                        {getPiiLabel(ep.pii)}
                      </Badge>
                    </div>
                    {/* 显示创建者和部门（高管可见全部，部门负责人可见本部门） */}
                    {(isExecutive || isManager) && (
                      <div className="flex items-center gap-2 text-xs text-ink-400">
                        <User size={12} />
                        <span>{ep.creatorName}</span>
                        {isExecutive && (
                          <>
                            <span>•</span>
                            <Building2 size={12} />
                            <span>{ep.dept}</span>
                          </>
                        )}
                      </div>
                    )}
                  </div>
                  <div className="flex items-center gap-2">
                    {/* 显示授权人数 */}
                    {(isExecutive || isManager) && ep.authorizedUsers && (
                      <Badge variant="neutral" size="sm">
                        <Users size={10} className="mr-1" />
                        {ep.authorizedUsers.length} 人授权
                      </Badge>
                    )}
                    <Badge variant={ep.providerType === 'byok' ? 'info' : 'neutral'} size="sm">
                      {ep.providerType === 'byok' ? 'BYOK' : '平台托管'}
                    </Badge>
                  </div>
                </div>
              </Card>
            </motion.div>
          ))}
        </motion.div>
      )}

      {/* Summary */}
      {filteredEndpoints.length > 0 && (
        <div className="mt-6 flex items-center justify-between text-sm text-ink-500">
          <span>
            共 {filteredEndpoints.length} 个 Endpoint，
            {filteredEndpoints.filter((ep) => ep.status === 'active').length} 个活跃
            {isExecutive && ` (全公司共 ${endpoints.length} 个)`}
          </span>
          {(isExecutive || isManager) && (
            <Button variant="ghost" size="sm">
              批量配置
            </Button>
          )}
        </div>
      )}

      {/* Create Modal */}
      <CreateEndpointModal
        isOpen={isCreateModalOpen}
        onClose={() => setIsCreateModalOpen(false)}
        onCreated={handleCreated}
      />
    </div>
  )
}
