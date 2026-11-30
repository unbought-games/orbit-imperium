import { createFileRoute } from '@tanstack/react-router'
import { NewspaperScreen } from '../features/newspaper/screen'
import { pressSearch } from '../features/newspaper/model'
export const Route = createFileRoute('/u/$universe/b/$body/newspaper')({
  staticData: { page: 'newspaper' },
  validateSearch: pressSearch,
  component: NewspaperScreen,
})
