import React, { useState } from 'react'
import { motion, AnimatePresence } from 'framer-motion'
import { Key, Copy, Check, AlertCircle, Shield, ChevronRight } from 'lucide-react'
import { Modal, ModalFooter } from '@/components/ui/Modal'
import { Button } from '@/components/ui/Button'
import { Input, Textarea, Select } from '@/components/ui/Input'
import { Toggle } from '@/components/ui/Toggle'
import { Badge } from '@/components/ui/Badge'
import { Card } from '@/components/ui/Card'
import { endpoints } from '@/lib/mockData'

interface CreateApiKeyModalProps {
  isOpen: boolean
  onClose: () => void
  onCreated?: (key: { name: string; secret: string }) => void
}

type Step = 'config' | 'permissions' | 'confirm' | 'success'

export function CreateApiKeyModal({ isOpen, onClose, onCreated }: CreateApiKeyModalProps) {
  const [step, setStep] = useState<Step>('config')
  const [loading, setLoading] = useState(false)
  const [copied, setCopied] = useState(false)

  // Form state
  const [name, setName] = useState('')
  const [description, setDescription] = useState('')
  const [expiration, setExpiration] = useState('never')
  const [selectedEndpoints, setSelectedEndpoints] = useState<string[]>([])
  const [rpmLimit, setRpmLimit] = useState('60')
  const [tpmLimit, setTpmLimit] = useState('100000')

  // Generated key
  const [generatedKey, setGeneratedKey] = useState('')

  const handleReset = () => {
    setStep('config')
    setName('')
    setDescription('')
    setExpiration('never')
    setSelectedEndpoints([])
    setRpmLimit('60')
    setTpmLimit('100000')
    setGeneratedKey('')
    setCopied(false)
  }

  const handleClose = () => {
    handleReset()
    onClose()
  }

  const handleCreate = async () => {
    setLoading(true)
    // Simulate API call
    await new Promise((resolve) => setTimeout(resolve, 1500))
    const mockKey = `sk-air-${Math.random().toString(36).substring(2, 10)}${Math.random().toString(36).substring(2, 10)}`
    setGeneratedKey(mockKey)
    setLoading(false)
    setStep('success')
    onCreated?.({ name, secret: mockKey })
  }

  const handleCopy = async () => {
    await navigator.clipboard.writeText(generatedKey)
    setCopied(true)
    setTimeout(() => setCopied(false), 2000)
  }

  const toggleEndpoint = (id: string) => {
    setSelectedEndpoints((prev) =>
      prev.includes(id) ? prev.filter((e) => e !== id) : [...prev, id]
    )
  }

  const canProceed = () => {
    switch (step) {
      case 'config':
        return name.trim().length > 0
      case 'permissions':
        return selectedEndpoints.length > 0
      case 'confirm':
        return true
      default:
        return false
    }
  }

  const renderStep = () => {
    switch (step) {
      case 'config':
        return (
          <motion.div
            initial={{ opacity: 0, x: 20 }}
            animate={{ opacity: 1, x: 0 }}
            exit={{ opacity: 0, x: -20 }}
            className="space-y-6"
          >
            <Input
              label="Key 名称"
              placeholder="例如: Production API Key"
              value={name}
              onChange={(e) => setName(e.target.value)}
              hint="用于标识此 API Key 的用途"
            />

            <Textarea
              label="描述 (可选)"
              placeholder="描述此 Key 的用途..."
              value={description}
              onChange={(e) => setDescription(e.target.value)}
              rows={3}
            />

            <Select
              label="过期时间"
              value={expiration}
              onChange={(e) => setExpiration(e.target.value)}
              options={[
                { value: 'never', label: '永不过期' },
                { value: '30d', label: '30 天' },
                { value: '90d', label: '90 天' },
                { value: '1y', label: '1 年' },
              ]}
            />
          </motion.div>
        )

      case 'permissions':
        return (
          <motion.div
            initial={{ opacity: 0, x: 20 }}
            animate={{ opacity: 1, x: 0 }}
            exit={{ opacity: 0, x: -20 }}
            className="space-y-6"
          >
            <div>
              <label className="block text-sm font-medium text-ink-700 mb-3">
                允许访问的 Endpoints
              </label>
              <div className="space-y-2">
                {endpoints.map((ep) => (
                  <Card
                    key={ep.id}
                    hover
                    onClick={() => toggleEndpoint(ep.id)}
                    className={`p-4 cursor-pointer transition-all ${
                      selectedEndpoints.includes(ep.id)
                        ? 'border-accent-500 ring-1 ring-accent-500/20'
                        : ''
                    }`}
                  >
                    <div className="flex items-center justify-between">
                      <div className="flex items-center gap-3">
                        <div
                          className={`w-4 h-4 rounded-full border-2 flex items-center justify-center transition-colors ${
                            selectedEndpoints.includes(ep.id)
                              ? 'border-accent-500 bg-accent-500'
                              : 'border-ink-300'
                          }`}
                        >
                          {selectedEndpoints.includes(ep.id) && (
                            <Check size={10} className="text-white" />
                          )}
                        </div>
                        <div>
                          <p className="font-medium text-ink-900">{ep.name}</p>
                          <p className="text-xs text-ink-500">
                            {ep.model} • {ep.provider}
                          </p>
                        </div>
                      </div>
                      <Badge variant={ep.status === 'active' ? 'success' : 'neutral'} dot>
                        {ep.status === 'active' ? '活跃' : '未活跃'}
                      </Badge>
                    </div>
                  </Card>
                ))}
              </div>
            </div>

            <div className="grid grid-cols-2 gap-4">
              <Input
                label="RPM 限制 (请求/分)"
                type="number"
                value={rpmLimit}
                onChange={(e) => setRpmLimit(e.target.value)}
              />
              <Input
                label="TPM 限制 (Token/分)"
                type="number"
                value={tpmLimit}
                onChange={(e) => setTpmLimit(e.target.value)}
              />
            </div>
          </motion.div>
        )

      case 'confirm':
        return (
          <motion.div
            initial={{ opacity: 0, x: 20 }}
            animate={{ opacity: 1, x: 0 }}
            exit={{ opacity: 0, x: -20 }}
            className="space-y-6"
          >
            <div className="bg-ink-50 rounded-xl p-6 border border-ink-100">
              <h4 className="font-semibold text-ink-900 mb-4">确认配置</h4>

              <div className="space-y-4 text-sm">
                <div className="flex justify-between">
                  <span className="text-ink-500">名称</span>
                  <span className="font-medium text-ink-900">{name}</span>
                </div>
                <div className="flex justify-between">
                  <span className="text-ink-500">过期时间</span>
                  <span className="font-medium text-ink-900">
                    {expiration === 'never' ? '永不过期' : expiration}
                  </span>
                </div>
                <div className="flex justify-between">
                  <span className="text-ink-500">Endpoints</span>
                  <span className="font-medium text-ink-900">
                    {selectedEndpoints.length} 个
                  </span>
                </div>
                <div className="flex justify-between">
                  <span className="text-ink-500">配额限制</span>
                  <span className="font-medium text-ink-900">
                    {rpmLimit} RPM / {parseInt(tpmLimit).toLocaleString()} TPM
                  </span>
                </div>
              </div>
            </div>

            <div className="flex items-start gap-3 p-4 bg-warning-500/5 border border-warning-500/20 rounded-lg">
              <AlertCircle size={20} className="text-warning-500 shrink-0 mt-0.5" />
              <div>
                <p className="text-sm font-medium text-warning-500">注意</p>
                <p className="text-sm text-ink-600 mt-0.5">
                  API Key 创建后只会显示一次，请务必妥善保存。
                </p>
              </div>
            </div>
          </motion.div>
        )

      case 'success':
        return (
          <motion.div
            initial={{ opacity: 0, scale: 0.95 }}
            animate={{ opacity: 1, scale: 1 }}
            className="text-center py-6"
          >
            <div className="w-16 h-16 rounded-full bg-success-500/10 flex items-center justify-center mx-auto mb-6">
              <Check size={32} className="text-success-500" />
            </div>
            <h3 className="text-xl font-semibold text-ink-900 mb-2">
              API Key 创建成功
            </h3>
            <p className="text-sm text-ink-500 mb-6">
              请复制并安全保存您的 API Key，此密钥只显示一次。
            </p>

            <div className="bg-ink-900 rounded-xl p-4 mb-6">
              <div className="flex items-center justify-between">
                <code className="text-sm text-success-500 font-mono break-all">
                  {generatedKey}
                </code>
                <Button
                  variant="ghost"
                  size="sm"
                  onClick={handleCopy}
                  className="shrink-0 ml-3 text-ink-400 hover:text-white"
                  icon={copied ? <Check size={16} /> : <Copy size={16} />}
                >
                  {copied ? '已复制' : '复制'}
                </Button>
              </div>
            </div>

            <div className="flex items-start gap-3 p-4 bg-error-500/5 border border-error-500/20 rounded-lg text-left">
              <Shield size={20} className="text-error-500 shrink-0 mt-0.5" />
              <div>
                <p className="text-sm font-medium text-error-500">安全提示</p>
                <p className="text-sm text-ink-600 mt-0.5">
                  此密钥拥有访问 API 的权限，请勿将其分享给他人或提交到代码仓库中。
                </p>
              </div>
            </div>
          </motion.div>
        )
    }
  }

  const steps = ['基本配置', '权限设置', '确认创建']
  const currentStepIndex = step === 'config' ? 0 : step === 'permissions' ? 1 : 2

  return (
    <Modal
      isOpen={isOpen}
      onClose={handleClose}
      title={step === 'success' ? undefined : '创建 API Key'}
      description={step === 'success' ? undefined : '创建新的 API 密钥用于访问平台服务'}
      size="lg"
    >
      {/* Progress Steps */}
      {step !== 'success' && (
        <div className="flex items-center justify-center gap-2 mb-6">
          {steps.map((s, idx) => (
            <React.Fragment key={s}>
              <div className="flex items-center gap-2">
                <div
                  className={`w-7 h-7 rounded-full flex items-center justify-center text-sm font-medium transition-colors ${
                    idx < currentStepIndex
                      ? 'bg-success-500 text-white'
                      : idx === currentStepIndex
                      ? 'bg-accent-500 text-white'
                      : 'bg-ink-100 text-ink-400'
                  }`}
                >
                  {idx < currentStepIndex ? <Check size={14} /> : idx + 1}
                </div>
                <span
                  className={`text-sm ${
                    idx === currentStepIndex
                      ? 'text-ink-900 font-medium'
                      : 'text-ink-400'
                  }`}
                >
                  {s}
                </span>
              </div>
              {idx < steps.length - 1 && (
                <ChevronRight size={16} className="text-ink-300" />
              )}
            </React.Fragment>
          ))}
        </div>
      )}

      <AnimatePresence mode="wait">{renderStep()}</AnimatePresence>

      {step !== 'success' && (
        <ModalFooter>
          <Button variant="secondary" onClick={step === 'config' ? handleClose : () => setStep(step === 'permissions' ? 'config' : 'permissions')}>
            {step === 'config' ? '取消' : '上一步'}
          </Button>
          {step === 'confirm' ? (
            <Button onClick={handleCreate} loading={loading} disabled={!canProceed()}>
              创建 API Key
            </Button>
          ) : (
            <Button
              onClick={() => setStep(step === 'config' ? 'permissions' : 'confirm')}
              disabled={!canProceed()}
            >
              下一步
            </Button>
          )}
        </ModalFooter>
      )}

      {step === 'success' && (
        <ModalFooter>
          <Button onClick={handleClose} className="w-full">
            完成
          </Button>
        </ModalFooter>
      )}
    </Modal>
  )
}
