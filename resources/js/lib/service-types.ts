import type { BadgeColor } from '@fluxui-dev/react';

import type { ServiceType } from '@/types/pages/services';

/** `App\Enums\SelfHostedServiceType`: the value order, `label()` and `color()` of the old enum. */
export const serviceTypes: { value: ServiceType; label: string; color: BadgeColor }[] = [
    { value: 'alby', label: 'Alby', color: 'amber' },
    { value: 'btcpay_server', label: 'BTCPay Server', color: 'green' },
    { value: 'electrum_fulcrum_server', label: 'Electrum/Fulcrum Server', color: 'cyan' },
    { value: 'lnbits_server', label: 'LNbits Server', color: 'violet' },
    { value: 'mempool', label: 'Mempool', color: 'blue' },
    { value: 'nostr_blossom_server', label: 'Nostr Blossom', color: 'rose' },
    { value: 'nostr_client', label: 'Nostr Client', color: 'pink' },
    { value: 'nostr_relay_server', label: 'Nostr Relay', color: 'fuchsia' },
    { value: 'pkarr_dns_server', label: 'Pkarr DNS Server', color: 'orange' },
    { value: 'other', label: 'Other', color: 'zinc' },
];

/**
 * The hue as a 10px swatch beside the label. The old soft badges put coloured text on a tint of the same hue and
 * needed per-hue overrides to reach 4.5:1; here the label stays ink and the colour only marks, so no hue can fail.
 */
export const serviceTypeSwatch: Partial<Record<BadgeColor, string>> = {
    amber: 'bg-amber-500',
    green: 'bg-green-600',
    cyan: 'bg-cyan-500',
    violet: 'bg-violet-500',
    blue: 'bg-blue-500',
    rose: 'bg-rose-500',
    pink: 'bg-pink-500',
    fuchsia: 'bg-fuchsia-500',
    orange: 'bg-orange-500',
    zinc: 'bg-zinc-500',
};

export function serviceType(value: ServiceType) {
    return serviceTypes.find((type) => type.value === value) ?? serviceTypes[serviceTypes.length - 1];
}
