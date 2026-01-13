import React, { useState, useMemo } from 'react'
import { motion } from 'framer-motion'
import {
  Key,
  Plus,
  Search,
  Copy,
  RefreshCw,
  Trash2,
  MoreHorizontal,
  Activity,
  Zap,
  Clock,
  ChevronDown,
  ExternalLink,
  User,
  Building2,
  Crown,
  Briefcase,
  Users,
  Info,
} from 'lucide-react'
import { Card, CardContent } from '@/components/ui/Card'
import { Button } from '@/components/ui/Button'
import { Badge, StatusBadge } from '@/components/ui/Badge'
import { Input } from '@/components/ui/Input'
import { PageHeader } from '@/components/layout/PageHeader'
import { EmptyState } from '@/components/ui/EmptyState'
import { CreateApiKeyModal } from '@/components/modals/CreateApiKeyModal'
import { formatNumber } from '@/lib/utils'
import { apiKeys as initialApiKeys } from '@/lib/mockData'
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

export function ApiKeys() {
  const { user } = useUser()
  const { isExecutive, isManager } = useRoleAccess()

  const [searchQuery, setSearchQuery] = useState('')
  const [isCreateModalOpen, setIsCreateModalOpen] = useState(false)
  const [apiKeys, setApiKeys] = useState(initialApiKeys)
  const [copiedId, setCopiedId] = useState<string | null>(null)

  // 根据角色过滤可见的 API Keys
  const visibleKeys = useMemo(() => {
    if (isExecutive) {
      // 高管：看到所有
      return apiKeys
    } else if (isManager) {
      // 部门负责人：看到本部门所有
      return apiKeys.filter(key => key.dept === user?.dept)
    } else {
      // 员工：只看到自己创建的
      return apiKeys.filter(key => key.creatorId === user?.email)
    }
  }, [apiKeys, user, isExecutive, isManager])

  const filteredKeys = visibleKeys.filter(
    (key) =>
      key.name.toLowerCase().includes(searchQuery.toLowerCase()) ||
      key.prefix.toLowerCase().includes(searchQuery.toLowerCase())
  )

  const handleCopyPrefix = async (id: string, prefix: string) => {
    await navigator.clipboard.writeText(prefix)
    setCopiedId(id)
    setTimeout(() => setCopiedId(null), 2000)
  }

  const handleDelete = (id: string) => {
    const keyToDelete = apiKeys.find(k => k.id === id)

    // 权限检查
    if (!isExecutive && !isManager && keyToDelete?.creatorId !== user?.email) {
      alert('您只能删除自己创建的 API Key')
      return
    }
    if (isManager && !isExecutive && keyToDelete?.dept !== user?.dept) {
      alert('您只能删除本部门的 API Key')
      return
    }

    if (window.confirm('确定要删除这个 API Key 吗？此操作不可撤销。')) {
      setApiKeys((prev) => prev.filter((k) => k.id !== id))
    }
  }

  const handleCreated = (key: { name: string; secret: string }) => {
    // Add the new key to the list
    const newKey = {
      id: `ak_${Date.now()}`,
      name: key.name,
      prefix: key.secret.substring(0, 12),
      created: new Date().toLocaleDateString('zh-CN'),
      lastUsed: '从未使用',
      status: 'active' as const,
      endpoints: [],
      requestsToday: 0,
      tokensToday: 0,
      creatorId: user?.email || '',
      creatorName: user?.name || '',
      dept: user?.dept || '',
    }
    setApiKeys((prev) => [newKey, ...prev])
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
          <User size={12} className="mr-1" />
          我的
        </Badge>
      )
    }
  }

  // 检查是否可以删除
  const canDelete = (key: typeof apiKeys[0]) => {
    if (isExecutive) return true
    if (isManager && key.dept === user?.dept) return true
    return key.creatorId === user?.email
  }

  return (
    <div>
      <PageHeader
        title="API Keys"
        description={
          <div className="flex items-center gap-2">
            <span>管理您的 API 密钥，用于访问平台服务</span>
            {getRoleBadge()}
          </div>
        }
        action={
          <Button
            icon={<Plus size={18} />}
            onClick={() => setIsCreateModalOpen(true)}
          >
            创建 API Key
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
                <span>作为部门负责人，您可以查看和管理 <strong>{user?.dept}</strong> 的所有 API Keys</span>
              ) : (
                <span>您只能查看自己创建的 API Keys。如需查看更多，请联系部门负责人</span>
              )}
            </div>
          </div>
        </div>
      )}

      {/* Search & Filters */}
      <div className="flex items-center gap-4 mb-6">
        <div className="flex-1 max-w-md">
          <Input
            placeholder="搜索 API Key..."
            value={searchQuery}
            onChange={(e) => setSearchQuery(e.target.value)}
            icon={<Search size={18} />}
          />
        </div>
        <Button variant="secondary" icon={<ChevronDown size={16} />}>
          状态筛选
        </Button>
      </div>

      {/* Keys List */}
      {filteredKeys.length === 0 ? (
        <Card className="p-8">
          <EmptyState
            icon={<Key size={24} />}
            title={visibleKeys.length === 0 ? "暂无 API Key" : "无匹配结果"}
            description={visibleKeys.length === 0 ? "创建您的第一个 API Key 开始使用平台服务" : "尝试其他搜索关键词"}
            actionLabel="创建 API Key"
            onAction={() => setIsCreateModalOpen(true)}
          />
        </Card>
      ) : (
        <motion.div
          variants={container}
          initial="hidden"
          animate="show"
          className="space-y-4"
        >
          {filteredKeys.map((key) => (
            <motion.div key={key.id} variants={item}>
              <Card
                hover
                className="p-6 group"
              >
                <div className="flex items-start justify-between">
                  {/* Key Info */}
                  <div className="flex items-start gap-4">
                    <div
                      className={`p-3 rounded-xl ${
                        key.status === 'active'
                          ? 'bg-accent-500/10 text-accent-500'
                          : 'bg-ink-100 text-ink-400'
                      }`}
                    >
                      <Key size={22} />
                    </div>
                    <div>
                      <div className="flex items-center gap-3 mb-1">
                        <h3 className="font-semibold text-ink-900">{key.name}</h3>
                        <StatusBadge status={key.status} />
                      </div>
                      <div className="flex items-center gap-2 mb-3">
                        <code className="text-sm text-ink-500 font-mono bg-ink-50 px-2 py-0.5 rounded">
                          {key.prefix}...xxxx
                        </code>
                        <button
                          onClick={() => handleCopyPrefix(key.id, key.prefix)}
                          className="p-1 text-ink-400 hover:text-accent-500 transition-colors"
                          title="复制前缀"
                        >
                          {copiedId === key.id ? (
                            <span className="text-success-500 text-xs">已复制</span>
                          ) : (
                            <Copy size={14} />
                          )}
                        </button>
                      </div>

                      {/* Stats */}
                      <div className="flex items-center gap-6 text-sm">
                        <div className="flex items-center gap-1.5 text-ink-500">
                          <Activity size={14} />
                          <span>今日请求: </span>
                          <span className="font-medium text-ink-700">
                            {formatNumber(key.requestsToday)}
                          </span>
                        </div>
                        <div className="flex items-center gap-1.5 text-ink-500">
                          <Zap size={14} />
                          <span>今日 Token: </span>
                          <span className="font-medium text-ink-700">
                            {formatNumber(key.tokensToday)}
                          </span>
                        </div>
                      </div>

                      {/* Meta */}
                      <div className="flex items-center gap-4 mt-3 text-xs text-ink-400">
                        <span>创建于 {key.created}</span>
                        <span>•</span>
                        <span className="flex items-center gap-1">
                          <Clock size={12} />
                          最后使用: {key.lastUsed}
                        </span>
                        {/* 显示创建者信息（高管和部门负责人可见） */}
                        {(isExecutive || isManager) && key.creatorId !== user?.email && (
                          <>
                            <span>•</span>
                            <span className="flex items-center gap-1">
                              <User size={12} />
                              创建者: {key.creatorName}
                            </span>
                          </>
                        )}
                        {/* 高管可见部门 */}
                        {isExecutive && (
                          <>
                            <span>•</span>
                            <span className="flex items-center gap-1">
                              <Building2 size={12} />
                              {key.dept}
                            </span>
                          </>
                        )}
                      </div>

                      {/* Endpoints */}
                      {key.endpoints.length > 0 && (
                        <div className="flex items-center gap-2 mt-3">
                          <span className="text-xs text-ink-500">Endpoints:</span>
                          <div className="flex items-center gap-1.5">
                            {key.endpoints.slice(0, 2).map((ep) => (
                              <Badge key={ep} variant="neutral" size="sm">
                                {ep}
                              </Badge>
                            ))}
                            {key.endpoints.length > 2 && (
                              <Badge variant="neutral" size="sm">
                                +{key.endpoints.length - 2}
                              </Badge>
                            )}
                          </div>
                        </div>
                      )}
                    </div>
                  </div>

                  {/* Actions */}
                  <div className="flex items-center gap-1 opacity-0 group-hover:opacity-100 transition-opacity">
                    <button
                      className="p-2 text-ink-400 hover:text-accent-500 hover:bg-accent-500/5 rounded-lg transition-colors"
                      title="查看详情"
                    >
                      <ExternalLink size={18} />
                    </button>
                    <button
                      className="p-2 text-ink-400 hover:text-warning-500 hover:bg-warning-500/5 rounded-lg transition-colors"
                      title="刷新 Key"
                    >
                      <RefreshCw size={18} />
                    </button>
                    {canDelete(key) && (
                      <button
                        onClick={() => handleDelete(key.id)}
                        className="p-2 text-ink-400 hover:text-error-500 hover:bg-error-500/5 rounded-lg transition-colors"
                        title="删除"
                      >
                        <Trash2 size={18} />
                      </button>
                    )}
                    <button className="p-2 text-ink-400 hover:text-ink-600 hover:bg-ink-100 rounded-lg transition-colors">
                      <MoreHorizontal size={18} />
                    </button>
                  </div>
                </div>
              </Card>
            </motion.div>
          ))}
        </motion.div>
      )}

      {/* Stats Summary */}
      {filteredKeys.length > 0 && (
        <div className="mt-6 flex items-center justify-between text-sm text-ink-500">
          <span>
            共 {filteredKeys.length} 个 API Key，
            {filteredKeys.filter((k) => k.status === 'active').length} 个活跃
            {isExecutive && ` (全公司共 ${apiKeys.length} 个)`}
          </span>
          <Button variant="ghost" size="sm">
            查看使用统计
          </Button>
        </div>
      )}

      {/* Create Modal */}
      <CreateApiKeyModal
        isOpen={isCreateModalOpen}
        onClose={() => setIsCreateModalOpen(false)}
        onCreated={handleCreated}
      />
    </div>
  )
}
