import { useEffect, useState } from 'react'
import { invoke } from '@tauri-apps/api/core'

function Versions(): React.JSX.Element {
  const [versions, setVersions] = useState<Record<string, string>>({})

  useEffect(() => {
    invoke<Record<string, string>>('get_app_versions')
      .then(setVersions)
      .catch(() => {})
  }, [])

  return (
    <ul className="versions">
      {Object.entries(versions).map(([name, version]) => (
        <li key={name}>
          {name} v{version}
        </li>
      ))}
    </ul>
  )
}

export default Versions
