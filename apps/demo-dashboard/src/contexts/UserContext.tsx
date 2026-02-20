import { createContext, useContext, useState, ReactNode } from 'react'

export interface User {
  id: string
  name: string
  email: string
  role: 'executive' | 'manager' | 'employee'
  dept: string
}

interface UserContextType {
  user: User | null
  login: (user: User) => void
  logout: () => void
  isAuthenticated: boolean
}

const UserContext = createContext<UserContextType | undefined>(undefined)

export function UserProvider({ children }: { children: ReactNode }) {
  const [user, setUser] = useState<User | null>(() => {
    // Check localStorage for existing session
    const saved = localStorage.getItem('orthic_user')
    return saved ? JSON.parse(saved) : null
  })

  const login = (userData: User) => {
    setUser(userData)
    localStorage.setItem('orthic_user', JSON.stringify(userData))
  }

  const logout = () => {
    setUser(null)
    localStorage.removeItem('orthic_user')
  }

  return (
    <UserContext.Provider
      value={{
        user,
        login,
        logout,
        isAuthenticated: !!user,
      }}
    >
      {children}
    </UserContext.Provider>
  )
}

export function useUser() {
  const context = useContext(UserContext)
  if (context === undefined) {
    throw new Error('useUser must be used within a UserProvider')
  }
  return context
}

// Helper to check role permissions
export function useRoleAccess() {
  const { user } = useUser()

  return {
    isExecutive: user?.role === 'executive',
    isManager: user?.role === 'manager' || user?.role === 'executive',
    isEmployee: !!user,
    canManageOrg: user?.role === 'executive',
    canManageDept: user?.role === 'executive' || user?.role === 'manager',
    canViewAllData: user?.role === 'executive',
    canViewDeptData: user?.role === 'executive' || user?.role === 'manager',
    userDept: user?.dept || '',
  }
}
