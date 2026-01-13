import React, { useState } from 'react'
import { motion, AnimatePresence } from 'framer-motion'
import { Check, ChevronRight, Server, Shield, Gauge, AlertCircle } from 'lucide-react'
import { Modal, ModalFooter } from '@/components/ui/Modal'
import { Button } from '@/components/ui/Button'
import { Input, Select, Textarea } from '@/components/ui/Input'
import { Toggle, LabeledToggle } from '@/components/ui/Toggle'
import { Card } from '@/components/ui/Card'
import { Badge } from '@/components/ui/Badge'
import { providers, platformProviders } from '@/lib/mockData'

interface CreateEndpointModalProps {
  isOpen: boolean
  onClose: () => void
  onCreated?: (endpoint: { name: string }) => void
}

type Step = 'provider' | 'model' | 'config' | 'confirm'

export function CreateEndpointModal({ isOpen, onClose, onCreated }: CreateEndpointModalProps) {
  const [step, setStep] = useState<Step>('provider')
  const [loading, setLoading] = useState(false)

  // Form state
  const [providerType, setProviderType] = useState<'platform' | 'byok'>('platform')
  const [selectedProvider, setSelectedProvider] = useState('')
  const [selectedModel, setSelectedModel] = useState('')
  const [endpointName, setEndpointName] = useState('')
  const [rpm, setRpm] = useState('60')
  const [tpm, setTpm] = useState('100000')
  const [piiAction, setPiiAction] = useState('mask')
  const [enableFallback, setEnableFallback] = useState(false)

  const handleReset = () => {
    setStep('provider')
    setProviderType('platform')
    setSelectedProvider('')
    setSelectedModel('')
    setEndpointName('')
    setRpm('60')
    setTpm('100000')
    setPiiAction('mask')
    setEnableFallback(false)
  }

  const handleClose = () => {
    handleReset()
    onClose()
  }

  const handleCreate = async () => {
    setLoading(true)
    await new Promise((resolve) => setTimeout(resolve, 1200))
    setLoading(false)
    onCreated?.({ name: endpointName })
    handleClose()
  }

  const canProceed = () => {
    switch (step) {
      case 'provider':
        return selectedProvider !== ''
      case 'model':
        return selectedModel !== ''
      case 'config':
        return endpointName.trim().length > 0
      case 'confirm':
        return true
      default:
        return false
    }
  }

  const getModels = () => {
    if (providerType === 'platform') {
      const provider = platformProviders.find((p) => p.name === selectedProvider)
      return provider?.models || []
    }
    // BYOK providers - use common models
    return ['gpt-4-turbo', 'gpt-4o', 'claude-3-opus', 'claude-3-sonnet']
  }

  const renderStep = () => {
    switch (step) {
      case 'provider':
        return (
          <motion.div
            initial={{ opacity: 0, x: 20 }}
            animate={{ opacity: 1, x: 0 }}
            exit={{ opacity: 0, x: -20 }}
            className="space-y-6"
          >
            {/* Provider Type Toggle */}
            <div className="flex bg-ink-100 p-1 rounded-xl">
              <button
                onClick={() => {
                  setProviderType('platform')
                  setSelectedProvider('')
                }}
                className={`flex-1 py-2.5 text-sm font-medium rounded-lg transition-all ${
                  providerType === 'platform'
                    ? 'bg-white shadow-sm text-ink-900'
                    : 'text-ink-500'
                }`}
              >
                平台提供
              </button>
              <button
                onClick={() => {
                  setProviderType('byok')
                  setSelectedProvider('')
                }}
                className={`flex-1 py-2.5 text-sm font-medium rounded-lg transition-all ${
                  providerType === 'byok'
                    ? 'bg-white shadow-sm text-ink-900'
                    : 'text-ink-500'
                }`}
              >
                自带 Key (BYOK)
              </button>
            </div>

            {/* Provider List */}
            <div className="space-y-2">
              {providerType === 'platform' ? (
                platformProviders.map((p) => (
                  <Card
                    key={p.name}
                    hover
                    onClick={() => setSelectedProvider(p.name)}
                    className={`p-4 cursor-pointer transition-all ${
                      selectedProvider === p.name
                        ? 'border-accent-500 ring-1 ring-accent-500/20'
                        : ''
                    }`}
                  >
                    <div className="flex items-center justify-between">
                      <div className="flex items-center gap-3">
                        <div
                          className={`w-4 h-4 rounded-full border-2 flex items-center justify-center transition-colors ${
                            selectedProvider === p.name
                              ? 'border-accent-500 bg-accent-500'
                              : 'border-ink-300'
                          }`}
                        >
                          {selectedProvider === p.name && (
                            <Check size={10} className="text-white" />
                          )}
                        </div>
                        <div>
                          <p className="font-medium text-ink-900">{p.name}</p>
                          <p className="text-xs text-ink-500">
                            {p.models.length} 个模型可用
                          </p>
                        </div>
                      </div>
                      <Badge variant="info">平台托管</Badge>
                    </div>
                  </Card>
                ))
              ) : providers.length > 0 ? (
                providers.map((p) => (
                  <Card
                    key={p.id}
                    hover
                    onClick={() => setSelectedProvider(p.id)}
                    className={`p-4 cursor-pointer transition-all ${
                      selectedProvider === p.id
                        ? 'border-accent-500 ring-1 ring-accent-500/20'
                        : ''
                    }`}
                  >
                    <div className="flex items-center justify-between">
                      <div className="flex items-center gap-3">
                        <div
                          className={`w-4 h-4 rounded-full border-2 flex items-center justify-center transition-colors ${
                            selectedProvider === p.id
                              ? 'border-accent-500 bg-accent-500'
                              : 'border-ink-300'
                          }`}
                        >
                          {selectedProvider === p.id && (
                            <Check size={10} className="text-white" />
                          )}
                        </div>
                        <div>
                          <p className="font-medium text-ink-900">{p.name}</p>
                          <p className="text-xs text-ink-500">
                            {p.type} • {p.keyPrefix}
                          </p>
                        </div>
                      </div>
                      <Badge variant="success" dot>
                        已连接
                      </Badge>
                    </div>
                  </Card>
                ))
              ) : (
                <div className="text-center py-8 text-ink-500">
                  <p>暂无 BYOK Provider</p>
                  <Button variant="ghost" size="sm" className="mt-2">
                    添加 Provider
                  </Button>
                </div>
              )}
            </div>
          </motion.div>
        )

      case 'model':
        return (
          <motion.div
            initial={{ opacity: 0, x: 20 }}
            animate={{ opacity: 1, x: 0 }}
            exit={{ opacity: 0, x: -20 }}
            className="space-y-4"
          >
            <p className="text-sm text-ink-500 mb-4">
              选择要使用的模型
            </p>
            <div className="grid grid-cols-2 gap-3">
              {getModels().map((model) => (
                <Card
                  key={model}
                  hover
                  onClick={() => setSelectedModel(model)}
                  className={`p-4 cursor-pointer transition-all ${
                    selectedModel === model
                      ? 'border-accent-500 ring-1 ring-accent-500/20'
                      : ''
                  }`}
                >
                  <div className="flex items-center gap-3">
                    <div
                      className={`w-4 h-4 rounded-full border-2 flex items-center justify-center transition-colors ${
                        selectedModel === model
                          ? 'border-accent-500 bg-accent-500'
                          : 'border-ink-300'
                      }`}
                    >
                      {selectedModel === model && (
                        <Check size={10} className="text-white" />
                      )}
                    </div>
                    <span className="font-medium text-ink-900">{model}</span>
                  </div>
                </Card>
              ))}
            </div>
          </motion.div>
        )

      case 'config':
        return (
          <motion.div
            initial={{ opacity: 0, x: 20 }}
            animate={{ opacity: 1, x: 0 }}
            exit={{ opacity: 0, x: -20 }}
            className="space-y-6"
          >
            <Input
              label="Endpoint 名称"
              placeholder="例如: Production-GPT4"
              value={endpointName}
              onChange={(e) => setEndpointName(e.target.value)}
            />

            <div className="grid grid-cols-2 gap-4">
              <Input
                label="RPM 限制 (请求/分)"
                type="number"
                value={rpm}
                onChange={(e) => setRpm(e.target.value)}
                icon={<Gauge size={16} />}
              />
              <Input
                label="TPM 限制 (Token/分)"
                type="number"
                value={tpm}
                onChange={(e) => setTpm(e.target.value)}
                icon={<Gauge size={16} />}
              />
            </div>

            <Select
              label="PII 处理策略"
              value={piiAction}
              onChange={(e) => setPiiAction(e.target.value)}
              options={[
                { value: 'mask', label: '脱敏 - 自动识别并遮蔽敏感信息' },
                { value: 'block', label: '阻断 - 检测到敏感信息时拒绝请求' },
                { value: 'allow', label: '允许 - 不做任何处理' },
              ]}
            />

            <div className="border-t border-ink-100 pt-4">
              <LabeledToggle
                label="启用降级路由"
                description="当主 Endpoint 不可用时自动切换到备用"
                checked={enableFallback}
                onChange={setEnableFallback}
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
              <h4 className="font-semibold text-ink-900 mb-4 flex items-center gap-2">
                <Server size={18} />
                Endpoint 配置
              </h4>

              <div className="space-y-3 text-sm">
                <div className="flex justify-between">
                  <span className="text-ink-500">名称</span>
                  <span className="font-medium text-ink-900">{endpointName}</span>
                </div>
                <div className="flex justify-between">
                  <span className="text-ink-500">Provider</span>
                  <span className="font-medium text-ink-900">
                    {providerType === 'platform'
                      ? selectedProvider
                      : providers.find((p) => p.id === selectedProvider)?.name}
                  </span>
                </div>
                <div className="flex justify-between">
                  <span className="text-ink-500">模型</span>
                  <span className="font-mono text-ink-900">{selectedModel}</span>
                </div>
                <div className="flex justify-between">
                  <span className="text-ink-500">配额限制</span>
                  <span className="font-medium text-ink-900">
                    {rpm} RPM / {parseInt(tpm).toLocaleString()} TPM
                  </span>
                </div>
                <div className="flex justify-between">
                  <span className="text-ink-500">PII 策略</span>
                  <Badge variant={piiAction === 'block' ? 'danger' : piiAction === 'mask' ? 'warning' : 'neutral'}>
                    {piiAction === 'mask' ? '脱敏' : piiAction === 'block' ? '阻断' : '允许'}
                  </Badge>
                </div>
              </div>
            </div>

            <div className="flex items-start gap-3 p-4 bg-accent-500/5 border border-accent-500/20 rounded-lg">
              <AlertCircle size={20} className="text-accent-500 shrink-0 mt-0.5" />
              <div>
                <p className="text-sm text-ink-600">
                  创建后，您可以将此 Endpoint 关联到 API Key 以开始使用。
                </p>
              </div>
            </div>
          </motion.div>
        )
    }
  }

  const steps = ['选择 Provider', '选择模型', '配置参数', '确认创建']
  const stepMap: Record<Step, number> = {
    provider: 0,
    model: 1,
    config: 2,
    confirm: 3,
  }
  const currentStepIndex = stepMap[step]

  const goBack = () => {
    const stepOrder: Step[] = ['provider', 'model', 'config', 'confirm']
    const currentIndex = stepOrder.indexOf(step)
    if (currentIndex > 0) {
      setStep(stepOrder[currentIndex - 1])
    } else {
      handleClose()
    }
  }

  const goNext = () => {
    const stepOrder: Step[] = ['provider', 'model', 'config', 'confirm']
    const currentIndex = stepOrder.indexOf(step)
    if (currentIndex < stepOrder.length - 1) {
      setStep(stepOrder[currentIndex + 1])
    }
  }

  return (
    <Modal
      isOpen={isOpen}
      onClose={handleClose}
      title="创建 Endpoint"
      description="配置模型端点以供 API 调用"
      size="lg"
    >
      {/* Progress Steps */}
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
                className={`text-sm hidden sm:inline ${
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

      <AnimatePresence mode="wait">{renderStep()}</AnimatePresence>

      <ModalFooter>
        <Button variant="secondary" onClick={goBack}>
          {step === 'provider' ? '取消' : '上一步'}
        </Button>
        {step === 'confirm' ? (
          <Button onClick={handleCreate} loading={loading}>
            创建 Endpoint
          </Button>
        ) : (
          <Button onClick={goNext} disabled={!canProceed()}>
            下一步
          </Button>
        )}
      </ModalFooter>
    </Modal>
  )
}
