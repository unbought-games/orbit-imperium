import {
  createClientUpdate,
  reloadStorageKey,
} from '../client-model/client-update'

export const clientUpdate = createClientUpdate({
  build: import.meta.env.ORBIT_CLIENT_BUILD,
  now: () => Date.now(),
  read: () => sessionStorage.getItem(reloadStorageKey),
  write: (value) => sessionStorage.setItem(reloadStorageKey, value),
  schedule: (callback, delay) => {
    setTimeout(callback, delay)
  },
  reload: () => location.reload(),
})

/** Announce a newer bundle while allowing the current request to finish. */
export function checkClientBuild(response: Response) {
  if (response.ok)
    clientUpdate.observe(response.headers.get('X-Orbit-Client-Build'))
}
