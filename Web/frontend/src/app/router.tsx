import { Navigate, Route, Routes } from 'react-router-dom'
import { DictatePage } from '../pages/DictatePage'
import { AppShell } from '../components/AppShell'

export function AppRouter() {
  return (
    <Routes>
      <Route element={<AppShell />}>
        <Route index element={<DictatePage />} />
        <Route path="files" element={<DictatePage />} />
        <Route path="history" element={<DictatePage />} />
        <Route path="settings" element={<DictatePage />} />
        <Route path="*" element={<Navigate to=".." relative="path" replace />} />
      </Route>
    </Routes>
  )
}
