export const RELEASES_URL = 'https://github.com/98tools/transcriptico/releases/latest'

export type DistributionPlatform = 'windows' | 'linux' | 'android' | 'ios'

export const DISTRIBUTIONS = [
  { id: 'windows-x64', label: 'Windows', platform: 'windows' },
  { id: 'windows-arm64', label: 'Windows ARM', platform: 'windows' },
  { id: 'linux-x64', label: 'Linux', platform: 'linux' },
  { id: 'linux-arm64', label: 'Linux ARM', platform: 'linux' },
  { id: 'android', label: 'Android', platform: 'android' },
  { id: 'ios', label: 'iOS', platform: 'ios' },
] as const
