export interface ParsedInvite {
  host: string;
  port?: number;
}

/**
 * Exact match to VoiceLink Rust `p2p_call.rs::build_invite_link`.
 * Intentionally omits any passphrase hash.
 */
export function buildInviteLink(host: string, port: number): string {
  const trimmed = host.trim().replace(/^\[|\]$/g, '');
  const formattedHost = trimmed.includes(':') ? `[${trimmed}]` : trimmed;
  return `voicelink://${formattedHost}:${port}`;
}

/**
 * Exact match to VoiceLink Rust `p2p_call.rs::parse_invite_link`.
 * Accepts `voicelink://host:port`, `voicelink://[ipv6]:port`, or bare addresses.
 */
export function parseInviteLink(input: string): ParsedInvite | { error: string } {
  const raw = input.trim();
  if (!raw) return { error: 'Invite link or address is empty.' };

  const withoutScheme = raw.replace(/^voicelink:\/\//i, '');
  const authority = withoutScheme.split('/')[0]?.trim() ?? '';
  if (!authority) return { error: 'Invite link is missing a host address.' };

  if (authority.startsWith('[')) {
    const closeIdx = authority.indexOf(']');
    if (closeIdx === -1) return { error: 'Invalid IPv6 bracket syntax.' };
    const host = authority.slice(1, closeIdx);
    const tail = authority.slice(closeIdx + 1);
    if (!tail) return { host };
    if (!tail.startsWith(':')) return { error: 'Unexpected characters after IPv6 address.' };
    const port = Number(tail.slice(1));
    if (!Number.isInteger(port) || port < 1 || port > 65535) {
      return { error: `Invalid port '${tail.slice(1)}'.` };
    }
    return { host, port };
  }

  const colons = (authority.match(/:/g) || []).length;
  if (colons >= 2) {
    return { host: authority };
  }

  const lastColon = authority.lastIndexOf(':');
  if (lastColon !== -1) {
    const host = authority.slice(0, lastColon).trim();
    const portStr = authority.slice(lastColon + 1);
    if (!host) return { error: 'Missing hostname before port.' };
    const port = Number(portStr);
    if (!Number.isInteger(port) || port < 1 || port > 65535) {
      return { error: `Invalid port '${portStr}'.` };
    }
    return { host, port };
  }

  return { host: authority };
}
