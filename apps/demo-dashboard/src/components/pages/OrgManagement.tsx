import { useState } from 'react'
import { motion } from 'framer-motion'
import {
  Building2,
  Users,
  Plus,
  Search,
  ChevronRight,
  ChevronDown,
  MoreHorizontal,
  Mail,
  UserPlus,
  Edit2,
  Trash2,
  Check,
  X,
  Crown,
  Briefcase,
  Shield,
  Settings,
  Phone,
  Calendar,
  TrendingUp,
  DollarSign,
} from 'lucide-react'
import { Card, CardHeader, CardTitle, CardContent } from '@/components/ui/Card'
import { Button } from '@/components/ui/Button'
import { Badge } from '@/components/ui/Badge'
import { Input, Select } from '@/components/ui/Input'
import { Tabs } from '@/components/ui/Tabs'
import { Modal, ModalHeader, ModalBody, ModalFooter } from '@/components/ui/Modal'
import { Toggle } from '@/components/ui/Toggle'
import { Progress } from '@/components/ui/Progress'
import {
  Table,
  TableHeader,
  TableBody,
  TableRow,
  TableHead,
  TableCell,
} from '@/components/ui/Table'
import { PageHeader } from '@/components/layout/PageHeader'
import { formatCurrency } from '@/lib/utils'
import { useUser, useRoleAccess } from '@/contexts/UserContext'

const container = {
  hidden: { opacity: 0 },
  show: {
    opacity: 1,
    transition: { staggerChildren: 0.05 },
  },
}

const item = {
  hidden: { opacity: 0, y: 16 },
  show: { opacity: 1, y: 0 },
}

// Organization data structure
const orgData = {
  company: {
    name: 'Acme Corp',
    totalEmployees: 520,
    departments: 8,
    monthlyBudget: 500000,
    usedBudget: 284530,
  },
  departments: [
    {
      id: 'dept_1',
      name: '研发中心',
      headcount: 156,
      budget: 150000,
      used: 98230,
      manager: { name: '张伟', email: 'zhangwei@acme.com', avatar: '张' },
      teams: [
        { id: 'team_1_1', name: '后端组', headcount: 45, lead: '李强' },
        { id: 'team_1_2', name: '前端组', headcount: 38, lead: '王芳' },
        { id: 'team_1_3', name: 'AI组', headcount: 42, lead: '陈明' },
        { id: 'team_1_4', name: '测试组', headcount: 31, lead: '赵磊' },
      ],
    },
    {
      id: 'dept_2',
      name: 'AI 实验室',
      headcount: 68,
      budget: 100000,
      used: 62150,
      manager: { name: '李明', email: 'liming@acme.com', avatar: '李' },
      teams: [
        { id: 'team_2_1', name: 'NLP组', headcount: 25, lead: '刘洋' },
        { id: 'team_2_2', name: 'CV组', headcount: 23, lead: '周杰' },
        { id: 'team_2_3', name: '算法组', headcount: 20, lead: '吴敏' },
      ],
    },
    {
      id: 'dept_3',
      name: '数据部门',
      headcount: 52,
      budget: 60000,
      used: 48320,
      manager: { name: '王芳', email: 'wangfang@acme.com', avatar: '王' },
      teams: [
        { id: 'team_3_1', name: '数据工程', headcount: 28, lead: '孙伟' },
        { id: 'team_3_2', name: '数据分析', headcount: 24, lead: '郑丽' },
      ],
    },
    {
      id: 'dept_4',
      name: '产品部',
      headcount: 45,
      budget: 40000,
      used: 32100,
      manager: { name: '陈静', email: 'chenjing@acme.com', avatar: '陈' },
      teams: [],
    },
    {
      id: 'dept_5',
      name: '运营部',
      headcount: 38,
      budget: 30000,
      used: 18050,
      manager: { name: '刘洋', email: 'liuyang@acme.com', avatar: '刘' },
      teams: [],
    },
  ],
}

const allMembers = [
  { id: 'usr_1', name: '张伟', email: 'zhangwei@acme.com', dept: '研发中心', team: '-', role: '部门负责人', status: 'active', mfa: true, joinDate: '2022-03-15', lastActive: '在线' },
  { id: 'usr_2', name: '李明', email: 'liming@acme.com', dept: 'AI实验室', team: '-', role: '部门负责人', status: 'active', mfa: true, joinDate: '2022-05-20', lastActive: '在线' },
  { id: 'usr_3', name: '王芳', email: 'wangfang@acme.com', dept: '研发中心', team: '前端组', role: '组长', status: 'active', mfa: true, joinDate: '2022-08-10', lastActive: '2小时前' },
  { id: 'usr_4', name: '陈明', email: 'chenming@acme.com', dept: '研发中心', team: 'AI组', role: '组长', status: 'active', mfa: true, joinDate: '2023-01-05', lastActive: '在线' },
  { id: 'usr_5', name: '赵磊', email: 'zhaolei@acme.com', dept: '研发中心', team: '后端组', role: '成员', status: 'active', mfa: false, joinDate: '2023-06-12', lastActive: '1天前' },
  { id: 'usr_6', name: '孙伟', email: 'sunwei@acme.com', dept: '数据部门', team: '数据工程', role: '组长', status: 'active', mfa: true, joinDate: '2022-11-08', lastActive: '在线' },
  { id: 'usr_7', name: '周杰', email: 'zhoujie@acme.com', dept: 'AI实验室', team: 'CV组', role: '组长', status: 'inactive', mfa: false, joinDate: '2023-02-28', lastActive: '7天前' },
  { id: 'usr_8', name: '吴敏', email: 'wumin@acme.com', dept: 'AI实验室', team: '算法组', role: '成员', status: 'active', mfa: true, joinDate: '2023-09-01', lastActive: '30分钟前' },
]

const roles = [
  { id: 'org_admin', name: '组织管理员', type: 'system', count: 3, color: 'bg-warning-500', permissions: ['all'] },
  { id: 'dept_head', name: '部门负责人', type: 'system', count: 8, color: 'bg-accent-500', permissions: ['dept_manage', 'member_manage', 'budget_view'] },
  { id: 'team_lead', name: '团队组长', type: 'system', count: 15, color: 'bg-accent-700', permissions: ['team_manage', 'member_view'] },
  { id: 'member', name: '普通成员', type: 'system', count: 480, color: 'bg-success-500', permissions: ['self_manage'] },
  { id: 'readonly', name: '只读用户', type: 'system', count: 14, color: 'bg-ink-400', permissions: ['view_only'] },
]

const permissionGroups = [
  {
    name: '组织管理',
    permissions: [
      { id: 'org_view', label: '查看组织架构' },
      { id: 'org_edit', label: '编辑组织架构' },
      { id: 'dept_create', label: '创建部门' },
      { id: 'dept_delete', label: '删除部门' },
    ],
  },
  {
    name: '成员管理',
    permissions: [
      { id: 'member_view', label: '查看成员信息' },
      { id: 'member_invite', label: '邀请成员' },
      { id: 'member_edit', label: '编辑成员信息' },
      { id: 'member_remove', label: '移除成员' },
    ],
  },
  {
    name: 'API & 资源',
    permissions: [
      { id: 'api_view', label: '查看 API Keys' },
      { id: 'api_create', label: '创建 API Keys' },
      { id: 'endpoint_manage', label: '管理 Endpoints' },
      { id: 'provider_manage', label: '管理 Providers' },
    ],
  },
  {
    name: '成本 & 预算',
    permissions: [
      { id: 'budget_view', label: '查看预算' },
      { id: 'budget_edit', label: '编辑预算' },
      { id: 'cost_view', label: '查看成本' },
      { id: 'report_export', label: '导出报表' },
    ],
  },
]

export function OrgManagement() {
  const { user } = useUser()
  const { isExecutive, isManager } = useRoleAccess()

  const [activeTab, setActiveTab] = useState('overview')
  const [selectedDept, setSelectedDept] = useState(orgData.departments[0])
  const [expandedDepts, setExpandedDepts] = useState<string[]>(['dept_1'])
  const [selectedRole, setSelectedRole] = useState(roles[0])
  const [searchQuery, setSearchQuery] = useState('')
  const [filterDept, setFilterDept] = useState('all')
  const [filterRole, setFilterRole] = useState('all')
  const [showInviteModal, setShowInviteModal] = useState(false)
  const [showMemberModal, setShowMemberModal] = useState(false)
  const [selectedMember, setSelectedMember] = useState<typeof allMembers[0] | null>(null)

  const tabs = [
    { id: 'overview', label: '组织概览', icon: <Building2 size={16} /> },
    { id: 'members', label: '成员管理', icon: <Users size={16} /> },
    { id: 'roles', label: '角色权限', icon: <Shield size={16} /> },
  ]

  const toggleDept = (id: string) => {
    setExpandedDepts((prev) =>
      prev.includes(id) ? prev.filter((d) => d !== id) : [...prev, id]
    )
  }

  const filteredMembers = allMembers.filter((m) => {
    const matchesSearch =
      m.name.toLowerCase().includes(searchQuery.toLowerCase()) ||
      m.email.toLowerCase().includes(searchQuery.toLowerCase())
    const matchesDept = filterDept === 'all' || m.dept === filterDept
    const matchesRole = filterRole === 'all' || m.role === filterRole
    return matchesSearch && matchesDept && matchesRole
  })

  const openMemberDetail = (member: typeof allMembers[0]) => {
    setSelectedMember(member)
    setShowMemberModal(true)
  }

  return (
    <div>
      <PageHeader
        title="组织管理"
        description={isExecutive ? '管理公司组织架构、成员和权限' : `管理 ${user?.dept} 团队成员`}
        action={
          (isExecutive || isManager) && (
            <Button icon={<UserPlus size={16} />} onClick={() => setShowInviteModal(true)}>
              邀请成员
            </Button>
          )
        }
        tabs={<Tabs tabs={tabs} activeTab={activeTab} onChange={setActiveTab} className="mt-4" />}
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
            {/* Company Stats - Only for executives */}
            {isExecutive && (
              <motion.div variants={item} className="grid grid-cols-4 gap-4">
                <Card className="p-5">
                  <div className="flex items-center gap-3 mb-3">
                    <div className="w-10 h-10 rounded-xl bg-accent-500/10 flex items-center justify-center">
                      <Users size={20} className="text-accent-500" />
                    </div>
                    <div>
                      <p className="text-sm text-ink-500">总员工数</p>
                      <p className="text-2xl font-bold text-ink-900">{orgData.company.totalEmployees}</p>
                    </div>
                  </div>
                  <p className="text-xs text-success-500 flex items-center gap-1">
                    <TrendingUp size={12} /> 本月新增 12 人
                  </p>
                </Card>
                <Card className="p-5">
                  <div className="flex items-center gap-3 mb-3">
                    <div className="w-10 h-10 rounded-xl bg-accent-600/10 flex items-center justify-center">
                      <Building2 size={20} className="text-accent-600" />
                    </div>
                    <div>
                      <p className="text-sm text-ink-500">部门数量</p>
                      <p className="text-2xl font-bold text-ink-900">{orgData.company.departments}</p>
                    </div>
                  </div>
                  <p className="text-xs text-ink-500">含 15 个子团队</p>
                </Card>
                <Card className="p-5">
                  <div className="flex items-center gap-3 mb-3">
                    <div className="w-10 h-10 rounded-xl bg-success-500/10 flex items-center justify-center">
                      <DollarSign size={20} className="text-success-500" />
                    </div>
                    <div>
                      <p className="text-sm text-ink-500">月度预算</p>
                      <p className="text-2xl font-bold text-ink-900">{formatCurrency(orgData.company.monthlyBudget)}</p>
                    </div>
                  </div>
                  <Progress value={(orgData.company.usedBudget / orgData.company.monthlyBudget) * 100} size="sm" />
                </Card>
                <Card className="p-5">
                  <div className="flex items-center gap-3 mb-3">
                    <div className="w-10 h-10 rounded-xl bg-warning-500/10 flex items-center justify-center">
                      <Shield size={20} className="text-warning-500" />
                    </div>
                    <div>
                      <p className="text-sm text-ink-500">MFA 覆盖率</p>
                      <p className="text-2xl font-bold text-ink-900">86%</p>
                    </div>
                  </div>
                  <p className="text-xs text-warning-500">72 人未启用</p>
                </Card>
              </motion.div>
            )}

            {/* Department Grid */}
            <motion.div variants={item}>
              <div className="flex items-center justify-between mb-4">
                <h3 className="text-lg font-semibold text-ink-900">
                  {isExecutive ? '部门列表' : '我的部门'}
                </h3>
                {isExecutive && (
                  <Button variant="secondary" size="sm" icon={<Plus size={14} />}>
                    新建部门
                  </Button>
                )}
              </div>

              <div className="grid grid-cols-2 gap-4">
                {(isExecutive ? orgData.departments : orgData.departments.filter(d => d.name === user?.dept?.split(' / ')[0])).map((dept) => (
                  <Card
                    key={dept.id}
                    className="p-5 hover:shadow-md-md transition-shadow cursor-pointer"
                    onClick={() => setSelectedDept(dept)}
                  >
                    <div className="flex items-start justify-between mb-4">
                      <div className="flex items-center gap-3">
                        <div className="w-12 h-12 rounded-xl bg-gradient-to-br from-accent-500 to-accent-700 flex items-center justify-center text-white font-bold text-lg">
                          {dept.name[0]}
                        </div>
                        <div>
                          <h4 className="font-semibold text-ink-900">{dept.name}</h4>
                          <p className="text-sm text-ink-500">{dept.headcount} 人</p>
                        </div>
                      </div>
                      <button className="p-2 text-ink-400 hover:text-ink-600 rounded-lg hover:bg-ink-100">
                        <MoreHorizontal size={18} />
                      </button>
                    </div>

                    {/* Manager */}
                    <div className="flex items-center gap-2 mb-4 pb-4 border-b border-ink-100">
                      <div className="w-8 h-8 rounded-full bg-accent-500/10 flex items-center justify-center text-accent-500 text-sm font-medium">
                        {dept.manager.avatar}
                      </div>
                      <div>
                        <p className="text-sm font-medium text-ink-900">{dept.manager.name}</p>
                        <p className="text-xs text-ink-500">负责人</p>
                      </div>
                    </div>

                    {/* Budget */}
                    <div className="mb-4">
                      <div className="flex justify-between text-sm mb-1.5">
                        <span className="text-ink-500">预算使用</span>
                        <span className="font-medium text-ink-900">
                          {formatCurrency(dept.used)} / {formatCurrency(dept.budget)}
                        </span>
                      </div>
                      <Progress
                        value={(dept.used / dept.budget) * 100}
                        size="sm"
                        variant={(dept.used / dept.budget) > 0.9 ? 'warning' : 'default'}
                      />
                    </div>

                    {/* Teams */}
                    {dept.teams.length > 0 && (
                      <div>
                        <p className="text-xs text-ink-500 mb-2">下属团队</p>
                        <div className="flex flex-wrap gap-2">
                          {dept.teams.map((team) => (
                            <Badge key={team.id} variant="secondary" size="sm">
                              {team.name} ({team.headcount})
                            </Badge>
                          ))}
                        </div>
                      </div>
                    )}
                  </Card>
                ))}
              </div>
            </motion.div>

            {/* Quick Stats for department */}
            {!isExecutive && (
              <motion.div variants={item}>
                <Card className="p-6">
                  <h3 className="font-semibold text-ink-900 mb-4">团队概况</h3>
                  <div className="grid grid-cols-3 gap-6">
                    <div>
                      <p className="text-sm text-ink-500 mb-1">团队成员</p>
                      <p className="text-2xl font-bold text-ink-900">
                        {orgData.departments.find(d => d.name === user?.dept?.split(' / ')[0])?.headcount || 0}
                      </p>
                    </div>
                    <div>
                      <p className="text-sm text-ink-500 mb-1">本月请求量</p>
                      <p className="text-2xl font-bold text-ink-900">38.6K</p>
                    </div>
                    <div>
                      <p className="text-sm text-ink-500 mb-1">预算使用率</p>
                      <p className="text-2xl font-bold text-ink-900">65%</p>
                    </div>
                  </div>
                </Card>
              </motion.div>
            )}
          </>
        )}

        {activeTab === 'members' && (
          <motion.div variants={item}>
            <Card>
              {/* Filters */}
              <div className="p-4 border-b border-ink-100 flex items-center gap-4">
                <Input
                  placeholder="搜索姓名或邮箱..."
                  icon={<Search size={16} />}
                  value={searchQuery}
                  onChange={(e) => setSearchQuery(e.target.value)}
                  className="w-72"
                />
                <Select
                  value={filterDept}
                  onChange={(e) => setFilterDept(e.target.value)}
                  options={[
                    { value: 'all', label: '所有部门' },
                    ...orgData.departments.map((d) => ({ value: d.name, label: d.name })),
                  ]}
                  className="w-40"
                />
                <Select
                  value={filterRole}
                  onChange={(e) => setFilterRole(e.target.value)}
                  options={[
                    { value: 'all', label: '所有角色' },
                    { value: '部门负责人', label: '部门负责人' },
                    { value: '组长', label: '组长' },
                    { value: '成员', label: '成员' },
                  ]}
                  className="w-40"
                />
                <div className="flex-1" />
                <span className="text-sm text-ink-500">
                  共 {filteredMembers.length} 人
                </span>
              </div>

              {/* Table */}
              <Table>
                <TableHeader>
                  <TableRow hover={false}>
                    <TableHead>成员</TableHead>
                    <TableHead>部门 / 团队</TableHead>
                    <TableHead>角色</TableHead>
                    <TableHead>状态</TableHead>
                    <TableHead>MFA</TableHead>
                    <TableHead>最近活跃</TableHead>
                    <TableHead align="right">操作</TableHead>
                  </TableRow>
                </TableHeader>
                <TableBody>
                  {filteredMembers.map((member) => (
                    <TableRow key={member.id} onClick={() => openMemberDetail(member)} className="cursor-pointer">
                      <TableCell>
                        <div className="flex items-center gap-3">
                          <div className={`w-9 h-9 rounded-full flex items-center justify-center text-white text-sm font-medium ${
                            member.role === '部门负责人'
                              ? 'bg-gradient-to-br from-accent-500 to-accent-700'
                              : member.role === '组长'
                              ? 'bg-gradient-to-br from-accent-600 to-accent-700'
                              : 'bg-gradient-to-br from-success-500 to-success-600'
                          }`}>
                            {member.name[0]}
                          </div>
                          <div>
                            <p className="font-medium text-ink-900">{member.name}</p>
                            <p className="text-xs text-ink-500">{member.email}</p>
                          </div>
                        </div>
                      </TableCell>
                      <TableCell>
                        <div>
                          <p className="text-ink-900">{member.dept}</p>
                          {member.team !== '-' && (
                            <p className="text-xs text-ink-500">{member.team}</p>
                          )}
                        </div>
                      </TableCell>
                      <TableCell>
                        <Badge
                          variant={
                            member.role === '部门负责人'
                              ? 'info'
                              : member.role === '组长'
                              ? 'secondary'
                              : 'neutral'
                          }
                          size="sm"
                        >
                          {member.role === '部门负责人' && <Briefcase size={12} className="mr-1" />}
                          {member.role}
                        </Badge>
                      </TableCell>
                      <TableCell>
                        <div className="flex items-center gap-2">
                          <span className={`w-2 h-2 rounded-full ${member.status === 'active' ? 'bg-success-500' : 'bg-ink-300'}`} />
                          <span className={member.status === 'active' ? 'text-success-500' : 'text-ink-500'}>
                            {member.status === 'active' ? '活跃' : '未活跃'}
                          </span>
                        </div>
                      </TableCell>
                      <TableCell>
                        {member.mfa ? (
                          <Badge variant="success" size="sm">
                            <Check size={12} /> 已启用
                          </Badge>
                        ) : (
                          <Badge variant="warning" size="sm">
                            <X size={12} /> 未启用
                          </Badge>
                        )}
                      </TableCell>
                      <TableCell className="text-ink-500">{member.lastActive}</TableCell>
                      <TableCell align="right">
                        <button
                          className="p-2 text-ink-400 hover:text-ink-600 rounded-lg hover:bg-ink-100"
                          onClick={(e) => { e.stopPropagation() }}
                        >
                          <MoreHorizontal size={18} />
                        </button>
                      </TableCell>
                    </TableRow>
                  ))}
                </TableBody>
              </Table>

              {/* Pagination */}
              <div className="px-6 py-4 border-t border-ink-100 flex items-center justify-between">
                <span className="text-sm text-ink-500">
                  显示 1-{filteredMembers.length} 共 {allMembers.length} 人
                </span>
                <div className="flex gap-2">
                  <Button variant="secondary" size="sm" disabled>上一页</Button>
                  <Button variant="secondary" size="sm">下一页</Button>
                </div>
              </div>
            </Card>
          </motion.div>
        )}

        {activeTab === 'roles' && (
          <div className="grid grid-cols-3 gap-6">
            {/* Role List */}
            <motion.div variants={item} className="space-y-3">
              <div className="flex items-center justify-between mb-2">
                <h3 className="font-semibold text-ink-900">角色列表</h3>
                {isExecutive && (
                  <Button variant="ghost" size="sm" icon={<Plus size={14} />}>
                    新建
                  </Button>
                )}
              </div>
              {roles.map((role) => (
                <Card
                  key={role.id}
                  hover
                  onClick={() => setSelectedRole(role)}
                  className={`p-4 cursor-pointer transition-all ${
                    selectedRole.id === role.id ? 'border-accent-500 ring-1 ring-accent-500/20' : ''
                  }`}
                >
                  <div className="flex items-center gap-3 mb-2">
                    <div className={`w-3 h-3 rounded-full ${role.color}`} />
                    <span className="font-semibold text-ink-900">{role.name}</span>
                  </div>
                  <div className="flex items-center justify-between">
                    <Badge variant={role.type === 'system' ? 'neutral' : 'info'} size="sm">
                      {role.type === 'system' ? '系统角色' : '自定义'}
                    </Badge>
                    <span className="text-sm text-ink-500">{role.count} 人</span>
                  </div>
                </Card>
              ))}
            </motion.div>

            {/* Permission Editor */}
            <motion.div variants={item} className="col-span-2">
              <Card className="p-6">
                <div className="flex items-center justify-between mb-6">
                  <div className="flex items-center gap-3">
                    <div className={`w-4 h-4 rounded-full ${selectedRole.color}`} />
                    <div>
                      <h3 className="font-bold text-ink-900">{selectedRole.name}</h3>
                      <p className="text-sm text-ink-500">{selectedRole.count} 位成员</p>
                    </div>
                  </div>
                  {selectedRole.type !== 'system' && isExecutive && (
                    <div className="flex gap-2">
                      <Button variant="secondary" size="sm" icon={<Edit2 size={14} />}>编辑</Button>
                      <Button variant="ghost" size="sm" icon={<Trash2 size={14} />} className="text-error-500">删除</Button>
                    </div>
                  )}
                </div>

                <div className="space-y-6">
                  {permissionGroups.map((group) => (
                    <div key={group.name}>
                      <h4 className="text-sm font-semibold text-ink-900 mb-3 pb-2 border-b border-ink-100">
                        {group.name}
                      </h4>
                      <div className="grid grid-cols-2 gap-3">
                        {group.permissions.map((perm) => {
                          const hasPermission = selectedRole.id === 'org_admin' ||
                            (selectedRole.id === 'dept_head' && ['org_view', 'member_view', 'member_invite', 'member_edit', 'api_view', 'api_create', 'budget_view', 'cost_view'].includes(perm.id)) ||
                            (selectedRole.id === 'team_lead' && ['org_view', 'member_view', 'api_view'].includes(perm.id)) ||
                            (selectedRole.id === 'member' && ['org_view', 'api_view'].includes(perm.id)) ||
                            (selectedRole.id === 'readonly' && ['org_view'].includes(perm.id))

                          return (
                            <label key={perm.id} className="flex items-center gap-3 p-2 rounded-lg hover:bg-ink-50 cursor-pointer">
                              <input
                                type="checkbox"
                                checked={hasPermission}
                                disabled={selectedRole.type === 'system'}
                                className="rounded text-accent-500 focus:ring-accent-500 disabled:opacity-50"
                                readOnly
                              />
                              <span className={`text-sm ${hasPermission ? 'text-ink-900' : 'text-ink-400'}`}>
                                {perm.label}
                              </span>
                            </label>
                          )
                        })}
                      </div>
                    </div>
                  ))}
                </div>

                {selectedRole.type === 'system' && (
                  <div className="mt-6 p-4 bg-ink-50 rounded-xl">
                    <p className="text-sm text-ink-600">
                      <strong>系统角色</strong> 的权限由系统预设，无法修改。如需自定义权限，请创建新角色。
                    </p>
                  </div>
                )}
              </Card>
            </motion.div>
          </div>
        )}
      </motion.div>

      {/* Invite Modal */}
      <Modal isOpen={showInviteModal} onClose={() => setShowInviteModal(false)} size="md">
        <ModalHeader onClose={() => setShowInviteModal(false)}>邀请新成员</ModalHeader>
        <ModalBody>
          <div className="space-y-4">
            <Input
              label="邮箱地址"
              placeholder="colleague@acme.com"
              type="email"
              icon={<Mail size={16} />}
            />
            <div className="grid grid-cols-2 gap-4">
              <Select
                label="部门"
                options={orgData.departments.map((d) => ({ value: d.id, label: d.name }))}
              />
              <Select
                label="角色"
                options={roles.map((r) => ({ value: r.id, label: r.name }))}
              />
            </div>
            <div className="p-4 bg-accent-500/5 rounded-xl">
              <p className="text-sm text-ink-600">
                邀请邮件将发送至该邮箱，有效期 7 天。受邀成员需完成注册流程后即可加入组织。
              </p>
            </div>
          </div>
        </ModalBody>
        <ModalFooter>
          <Button variant="secondary" onClick={() => setShowInviteModal(false)}>取消</Button>
          <Button icon={<Mail size={16} />}>发送邀请</Button>
        </ModalFooter>
      </Modal>

      {/* Member Detail Modal */}
      <Modal isOpen={showMemberModal} onClose={() => setShowMemberModal(false)} size="md">
        <ModalHeader onClose={() => setShowMemberModal(false)}>成员详情</ModalHeader>
        <ModalBody>
          {selectedMember && (
            <div className="space-y-6">
              {/* Profile Header */}
              <div className="flex items-center gap-4">
                <div className={`w-16 h-16 rounded-2xl flex items-center justify-center text-white text-2xl font-bold ${
                  selectedMember.role === '部门负责人'
                    ? 'bg-gradient-to-br from-accent-500 to-accent-700'
                    : selectedMember.role === '组长'
                    ? 'bg-gradient-to-br from-accent-600 to-accent-700'
                    : 'bg-gradient-to-br from-success-500 to-success-600'
                }`}>
                  {selectedMember.name[0]}
                </div>
                <div>
                  <h3 className="text-xl font-bold text-ink-900">{selectedMember.name}</h3>
                  <p className="text-ink-500">{selectedMember.email}</p>
                  <div className="flex items-center gap-2 mt-1">
                    <Badge variant={selectedMember.status === 'active' ? 'success' : 'neutral'} size="sm">
                      {selectedMember.status === 'active' ? '活跃' : '未活跃'}
                    </Badge>
                    <Badge variant="info" size="sm">{selectedMember.role}</Badge>
                  </div>
                </div>
              </div>

              {/* Info Grid */}
              <div className="grid grid-cols-2 gap-4">
                <div className="p-4 bg-ink-50 rounded-xl">
                  <p className="text-xs text-ink-500 mb-1">部门</p>
                  <p className="font-medium text-ink-900">{selectedMember.dept}</p>
                </div>
                <div className="p-4 bg-ink-50 rounded-xl">
                  <p className="text-xs text-ink-500 mb-1">团队</p>
                  <p className="font-medium text-ink-900">{selectedMember.team}</p>
                </div>
                <div className="p-4 bg-ink-50 rounded-xl">
                  <p className="text-xs text-ink-500 mb-1">入职日期</p>
                  <p className="font-medium text-ink-900">{selectedMember.joinDate}</p>
                </div>
                <div className="p-4 bg-ink-50 rounded-xl">
                  <p className="text-xs text-ink-500 mb-1">MFA 状态</p>
                  <p className={`font-medium ${selectedMember.mfa ? 'text-success-500' : 'text-warning-500'}`}>
                    {selectedMember.mfa ? '已启用' : '未启用'}
                  </p>
                </div>
              </div>

              {/* Usage Stats */}
              <div>
                <h4 className="font-semibold text-ink-900 mb-3">本月使用情况</h4>
                <div className="grid grid-cols-3 gap-4">
                  <div className="text-center p-4 border border-ink-200 rounded-xl">
                    <p className="text-2xl font-bold text-ink-900">2,156</p>
                    <p className="text-xs text-ink-500">API 请求</p>
                  </div>
                  <div className="text-center p-4 border border-ink-200 rounded-xl">
                    <p className="text-2xl font-bold text-ink-900">892K</p>
                    <p className="text-xs text-ink-500">Token 使用</p>
                  </div>
                  <div className="text-center p-4 border border-ink-200 rounded-xl">
                    <p className="text-2xl font-bold text-ink-900">$128</p>
                    <p className="text-xs text-ink-500">成本</p>
                  </div>
                </div>
              </div>
            </div>
          )}
        </ModalBody>
        <ModalFooter>
          <Button variant="secondary" onClick={() => setShowMemberModal(false)}>关闭</Button>
          {(isExecutive || isManager) && (
            <>
              <Button variant="secondary" icon={<Edit2 size={14} />}>编辑</Button>
              <Button variant="ghost" icon={<Trash2 size={14} />} className="text-error-500">移除</Button>
            </>
          )}
        </ModalFooter>
      </Modal>
    </div>
  )
}
