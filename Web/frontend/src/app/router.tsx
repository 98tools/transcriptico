import { Navigate, Route, Routes } from 'react-router-dom'
import { DictatePage } from '../pages/DictatePage'
import { FilesPage } from '../pages/FilesPage'
import { HistoryPage } from '../pages/HistoryPage'
import { SettingsPage } from '../pages/SettingsPage'
import { AppShell } from '../components/AppShell'

export function AppRouter() {
  return (
    <Routes>
      <Route element={<AppShell />}>
        <Route index element={<DictatePage />} />
        <Route path="files" element={<FilesPage />} />
        <Route path="history" element={<HistoryPage />} />
        <Route path="settings" element={<SettingsPage />} />
        <Route path="*" element={<Navigate to=".." relative="path" replace />} />
      </Route>
    </Routes>
  )
}
