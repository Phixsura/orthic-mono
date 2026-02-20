import React from 'react'
import { motion } from 'framer-motion'
import { Construction, ArrowRight } from 'lucide-react'
import { Card } from '@/components/ui/Card'
import { Button } from '@/components/ui/Button'
import { PageHeader } from '@/components/layout/PageHeader'

interface PlaceholderProps {
  title: string
  description?: string
  icon?: React.ReactNode
}

export function Placeholder({ title, description, icon }: PlaceholderProps) {
  return (
    <div>
      <PageHeader title={title} description={description} />

      <motion.div
        initial={{ opacity: 0, y: 20 }}
        animate={{ opacity: 1, y: 0 }}
        transition={{ duration: 0.4 }}
      >
        <Card className="p-16">
          <div className="text-center">
            <div className="w-20 h-20 rounded-full bg-ink-100 flex items-center justify-center mx-auto mb-6">
              {icon || <Construction size={32} className="text-ink-400" />}
            </div>
            <h3 className="text-xl font-semibold text-ink-900 mb-2">
              功能开发中
            </h3>
            <p className="text-ink-500 max-w-md mx-auto mb-8">
              {title}页面正在开发中，即将上线。如需了解更多信息，请联系管理员。
            </p>
            <div className="flex items-center justify-center gap-3">
              <Button variant="secondary">
                返回概览
              </Button>
              <Button icon={<ArrowRight size={18} />} iconPosition="right">
                了解更多
              </Button>
            </div>
          </div>
        </Card>
      </motion.div>
    </div>
  )
}
