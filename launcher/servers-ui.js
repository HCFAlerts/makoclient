export const QUICK_SERVERS = 3;
export const MAX_NAME = 32;
export const MAX_ADDRESS = 128;

export function validAddress(address) {
  if (!address || address.length > MAX_ADDRESS || address.startsWith("-"))
    return false;
  if (!/^[A-Za-z0-9._:-]+$/.test(address)) return false;
  const colon = address.lastIndexOf(":");
  if (colon < 0) return true;
  const host = address.slice(0, colon);
  const port = address.slice(colon + 1);
  return (
    host.length > 0 &&
    !host.includes(":") &&
    /^\d{1,5}$/.test(port) &&
    Number(port) <= 65535
  );
}

export function serverFormError(name, address) {
  const cleanName = name.trim();
  const cleanAddress = address.trim();
  if (!cleanName) return "Give the server a name.";
  if ([...cleanName].length > MAX_NAME)
    return `Keep the server name to ${MAX_NAME} characters.`;
  if (!cleanAddress) return "Type the server address.";
  if (!validAddress(cleanAddress)) return "That server address is not valid.";
  return null;
}

export function quickServers(servers) {
  return servers.slice(0, QUICK_SERVERS);
}
