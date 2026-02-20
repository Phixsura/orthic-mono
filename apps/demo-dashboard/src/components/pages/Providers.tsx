import React, { useState, useMemo } from 'react'
import { motion } from 'framer-motion'
import {
  Zap,
  Plus,
  Key,
  Edit2,
  Trash2,
  CheckCircle,
  ExternalLink,
  Info,
  Crown,
  Briefcase,
  User,
  Building2,
  Lock,
  EyeOff,
} from 'lucide-react'
import { Card, CardHeader, CardTitle, CardContent } from '@/components/ui/Card'
import { Button } from '@/components/ui/Button'
import { Badge } from '@/components/ui/Badge'
import { Progress } from '@/components/ui/Progress'
import { PageHeader } from '@/components/layout/PageHeader'
import { Modal, ModalFooter } from '@/components/ui/Modal'
import { Input, Select } from '@/components/ui/Input'
import { providers as initialProviders, platformProviders } from '@/lib/mockData'
import { formatNumber } from '@/lib/utils'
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

export function Providers() {
  const { user } = useUser()
  const { isExecutive, isManager } = useRoleAccess()

  const [providers, setProviders] = useState(initialProviders)
  const [isAddModalOpen, setIsAddModalOpen] = useState(false)
  const [newProvider, setNewProvider] = useState({
    name: '',
    type: 'OpenAI',
    apiKey: '',
  })
  const [loading, setLoading] = useState(false)

  // 员工不能看到 BYOK Provider 详情，只能看到名称
  const isEmployee = !isExecutive && !isManager

  // 根据角色过滤可见的 Providers
  const visibleProviders = useMemo(() => {
    if (isExecutive) {
      // 高管：看到所有
      return providers
    } else if (isManager) {
      // 部门负责人：看到本部门所有
      return providers.filter(p => p.dept === user?.dept)
    } else {
      // 员工：只能看到名称，不能看到详细信息（在渲染时处理）
      return providers
    }
  }, [providers, user, isExecutive, isManager])

  const handleAddProvider = async () => {
    if (isEmployee) {
      alert('您没有权限添加 Provider')
      return
    }

    setLoading(true)
    await new Promise((resolve) => setTimeout(resolve, 1000))

    const provider = {
      id: `pv_${Date.now()}`,
      name: newProvider.name,
      type: newProvider.type,
      keyPrefix: `${newProvider.apiKey.substring(0, 8)}...`,
      status: 'active' as const,
      source: 'byok' as const,
      created: new Date().toLocaleDateString('zh-CN'),
      usage: { used: 0, quota: 1000000 },
      creatorId: user?.email || '',
      creatorName: user?.name || '',
      dept: user?.dept || '',
    }

    setProviders((prev) => [...prev, provider])
    setIsAddModalOpen(false)
    setNewProvider({ name: '', type: 'OpenAI', apiKey: '' })
    setLoading(false)
  }

  const handleDelete = (id: string) => {
    const providerToDelete = providers.find(p => p.id === id)

    // 权限检查
    if (isEmployee) {
      alert('您没有权限删除 Provider')
      return
    }
    if (isManager && !isExecutive && providerToDelete?.dept !== user?.dept) {
      alert('您只能删除本部门的 Provider')
      return
    }

    if (window.confirm('确定要删除这个 Provider 吗？关联的 Endpoint 将无法使用。')) {
      setProviders((prev) => prev.filter((p) => p.id !== id))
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
        <Badge variant="neutral" size="sm">
          <EyeOff size={12} className="mr-1" />
          仅名称
        </Badge>
      )
    }
  }

  return (
    <div>
      <PageHeader
        title="Providers"
        description={
          <div className="flex items-center gap-2">
            <span>管理 LLM 服务提供商配置</span>
            {getRoleBadge()}
          </div>
        }
        action={
          !isEmployee ? (
            <Button
              icon={<Plus size={18} />}
              onClick={() => setIsAddModalOpen(true)}
            >
              添加 Provider
            </Button>
          ) : null
        }
      />

      {/* Permission Info for Employee */}
      {isEmployee && (
        <div className="mb-6 p-4 bg-ink-50 border border-ink-200 rounded-lg">
          <div className="flex items-start gap-3">
            <EyeOff size={18} className="text-ink-500 shrink-0 mt-0.5" />
            <div className="text-sm text-ink-600">
              <span>为保护敏感信息，您只能查看 Provider 名称。如需了解详情，请联系部门负责人</span>
            </div>
          </div>
        </div>
      )}

      <motion.div
        variants={container}
        initial="hidden"
        animate="show"
        className="space-y-8"
      >
        {/* Platform Providers */}
        <motion.div variants={item}>
          <div className="flex items-center gap-2 mb-4">
            <h3 className="text-xs font-bold text-ink-500 uppercase tracking-wider">
              平台提供 (Managed)
            </h3>
            <Badge variant="info" size="sm">
              无需配置
            </Badge>
          </div>
          <div className="grid grid-cols-1 md:grid-cols-3 gap-4">
            {platformProviders.map((provider) => (
              <Card key={provider.name} hover className="p-5">
                <div className="flex items-start justify-between mb-4">
                  <div className="flex items-center gap-3">
                    <div className="w-10 h-10 rounded-lg bg-gradient-to-br from-accent-500 to-accent-700 flex items-center justify-center">
                      <Zap size={20} className="text-white" />
                    </div>
                    <div>
                      <h4 className="font-semibold text-ink-900">{provider.name}</h4>
                      <p className="text-xs text-ink-500">
                        {provider.models.length} 个模型可用
                      </p>
                    </div>
                  </div>
                  <Badge variant="success" dot size="sm">
                    可用
                  </Badge>
                </div>
                <div className="flex flex-wrap gap-1.5">
                  {provider.models.slice(0, 3).map((model) => (
                    <Badge key={model} variant="neutral" size="sm">
                      {model}
                    </Badge>
                  ))}
                  {provider.models.length > 3 && (
                    <Badge variant="neutral" size="sm">
                      +{provider.models.length - 3}
                    </Badge>
                  )}
                </div>
              </Card>
            ))}
          </div>
        </motion.div>

        {/* BYOK Providers */}
        <motion.div variants={item}>
          <div className="flex items-center gap-2 mb-4">
            <h3 className="text-xs font-bold text-ink-500 uppercase tracking-wider">
              {isEmployee ? 'BYOK Providers' : '我的 Provider (BYOK)'}
            </h3>
          </div>

          {visibleProviders.length === 0 ? (
            <Card className="p-8">
              <div className="text-center">
                <div className="w-12 h-12 rounded-full bg-ink-100 flex items-center justify-center mx-auto mb-4">
                  <Key size={24} className="text-ink-400" />
                </div>
                <h4 className="font-medium text-ink-900 mb-1">暂无 BYOK Provider</h4>
                <p className="text-sm text-ink-500 mb-4">
                  {isEmployee ? '当前没有可用的 BYOK Provider' : '添加您自己的 API Key 以使用自有配额'}
                </p>
                {!isEmployee && (
                  <Button onClick={() => setIsAddModalOpen(true)} icon={<Plus size={18} />}>
                    添加 Provider
                  </Button>
                )}
              </div>
            </Card>
          ) : (
            <div className="space-y-4">
              {visibleProviders.map((provider) => (
                <Card key={provider.id} hover className="p-6 group">
                  <div className="flex items-start justify-between">
                    <div className="flex items-start gap-4">
                      <div className="p-3 rounded-xl bg-accent-600/10 text-accent-600">
                        <Key size={22} />
                      </div>
                      <div>
                        <div className="flex items-center gap-3 mb-1">
                          <h4 className="font-semibold text-ink-900">{provider.name}</h4>
                          <Badge variant="success" dot>
                            已连接
                          </Badge>
                        </div>

                        {/* 员工只能看到名称和类型 */}
                        {isEmployee ? (
                          <div className="flex items-center gap-3 text-sm text-ink-500">
                            <Badge variant="neutral" size="sm">
                              {provider.type}
                            </Badge>
                            <span className="flex items-center gap-1 text-xs text-ink-400">
                              <Lock size={12} />
                              详细信息已隐藏
                            </span>
                          </div>
                        ) : (
                          <>
                            <div className="flex items-center gap-3 text-sm text-ink-500">
                              <Badge variant="neutral" size="sm">
                                {provider.type}
                              </Badge>
                              <code className="font-mono text-xs bg-ink-50 px-2 py-0.5 rounded">
                                {provider.keyPrefix}
                              </code>
                            </div>

                            {/* Usage */}
                            <div className="mt-4 max-w-xs">
                              <div className="flex justify-between text-xs mb-1.5">
                                <span className="text-ink-500">免费额度使用</span>
                                <span className="text-ink-700">
                                  {formatNumber(provider.usage.used)} / {formatNumber(provider.usage.quota)}
                                </span>
                              </div>
                              <Progress
                                value={provider.usage.used}
                                max={provider.usage.quota}
                                size="sm"
                                variant={provider.usage.used > provider.usage.quota * 0.9 ? 'warning' : 'default'}
                              />
                            </div>

                            <div className="flex items-center gap-4 mt-3 text-xs text-ink-400">
                              <span>创建于 {provider.created}</span>
                              {provider.creatorName && (
                                <>
                                  <span>•</span>
                                  <span className="flex items-center gap-1">
                                    <User size={12} />
                                    {provider.creatorName}
                                  </span>
                                </>
                              )}
                              {isExecutive && provider.dept && (
                                <>
                                  <span>•</span>
                                  <span className="flex items-center gap-1">
                                    <Building2 size={12} />
                                    {provider.dept}
                                  </span>
                                </>
                              )}
                            </div>
                          </>
                        )}
                      </div>
                    </div>

                    {/* Actions - 只有高管和部门负责人可见 */}
                    {!isEmployee && (
                      <div className="flex items-center gap-1 opacity-0 group-hover:opacity-100 transition-opacity">
                        <button className="p-2 text-ink-400 hover:text-accent-500 hover:bg-accent-500/5 rounded-lg transition-colors">
                          <Edit2 size={18} />
                        </button>
                        <button
                          onClick={() => handleDelete(provider.id)}
                          className="p-2 text-ink-400 hover:text-error-500 hover:bg-error-500/5 rounded-lg transition-colors"
                        >
                          <Trash2 size={18} />
                        </button>
                      </div>
                    )}
                  </div>
                </Card>
              ))}
            </div>
          )}
        </motion.div>

        {/* Info Card */}
        <motion.div variants={item}>
          <Card className="p-5 bg-accent-500/5 border-accent-500/20">
            <div className="flex items-start gap-3">
              <Info size={20} className="text-accent-500 shrink-0 mt-0.5" />
              <div>
                <h4 className="font-medium text-ink-900 mb-1">关于 BYOK (Bring Your Own Key)</h4>
                <p className="text-sm text-ink-600">
                  {isEmployee
                    ? 'BYOK 允许团队使用自己的 API Key 访问模型服务。如需使用 BYOK，请联系部门负责人配置。'
                    : 'BYOK 允许您使用自己的 API Key 访问模型服务。您的 Key 将被加密存储，平台仅在请求时使用。使用 BYOK 可以利用您自己的配额和计费关系，适合有特殊需求的团队。'
                  }
                </p>
              </div>
            </div>
          </Card>
        </motion.div>
      </motion.div>

      {/* Add Provider Modal - 只有高管和部门负责人可用 */}
      {!isEmployee && (
        <Modal
          isOpen={isAddModalOpen}
          onClose={() => setIsAddModalOpen(false)}
          title="添加 Provider"
          description="添加您自己的 API Key"
          size="md"
        >
          <div className="space-y-6">
            <Input
              label="名称"
              placeholder="例如: My-OpenAI"
              value={newProvider.name}
              onChange={(e) => setNewProvider({ ...newProvider, name: e.target.value })}
              hint="用于标识此 Provider"
            />

            <Select
              label="Provider 类型"
              value={newProvider.type}
              onChange={(e) => setNewProvider({ ...newProvider, type: e.target.value })}
              options={[
                { value: 'OpenAI', label: 'OpenAI' },
                { value: 'Anthropic', label: 'Anthropic' },
                { value: 'DeepSeek', label: 'DeepSeek' },
                { value: 'Other', label: '其他 (OpenAI 兼容)' },
              ]}
            />

            <Input
              label="API Key"
              type="password"
              placeholder="sk-..."
              value={newProvider.apiKey}
              onChange={(e) => setNewProvider({ ...newProvider, apiKey: e.target.value })}
              hint="您的 API Key 将被加密存储"
              icon={<Key size={16} />}
            />

            <div className="flex items-start gap-3 p-4 bg-warning-500/5 border border-warning-500/20 rounded-lg">
              <Info size={18} className="text-warning-500 shrink-0 mt-0.5" />
              <p className="text-sm text-ink-600">
                请确保 API Key 具有足够的权限。添加后，您可以创建使用此 Provider 的 Endpoint。
              </p>
            </div>
          </div>

          <ModalFooter>
            <Button variant="secondary" onClick={() => setIsAddModalOpen(false)}>
              取消
            </Button>
            <Button
              onClick={handleAddProvider}
              loading={loading}
              disabled={!newProvider.name || !newProvider.apiKey}
            >
              添加 Provider
            </Button>
          </ModalFooter>
        </Modal>
      )}
    </div>
  )
}
