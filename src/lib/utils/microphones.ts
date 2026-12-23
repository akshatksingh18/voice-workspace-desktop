/** Which microphone a dictation uses, worked out as the backend does it. */

interface Device {
  name: string;
  is_default: boolean;
}

export const isDefaultMicrophone = (name: string | null | undefined) =>
  !name || name.toLowerCase() === "default";

/** The device Windows (or macOS) currently calls the default. */
export const systemDefaultMicrophone = (devices: Device[]) =>
  devices.find(
    (device) => device.is_default && !isDefaultMicrophone(device.name),
  )?.name;

/**
 * What stands in for a chosen microphone that is not connected: the first
 * connected backup, else the system default (`name` is undefined when that is
 * not known). Null when the chosen one is there, or the list is not loaded.
 */
export const microphoneStandIn = (
  selected: string | null | undefined,
  backups: string[],
  devices: Device[],
): { name: string | undefined; backup: boolean } | null => {
  const names = devices
    .map((device) => device.name)
    .filter((name) => !isDefaultMicrophone(name));
  if (
    isDefaultMicrophone(selected) ||
    names.length === 0 ||
    names.includes(selected as string)
  )
    return null;
  const backup = backups.find((name) => names.includes(name));
  return backup
    ? { name: backup, backup: true }
    : { name: systemDefaultMicrophone(devices), backup: false };
};
