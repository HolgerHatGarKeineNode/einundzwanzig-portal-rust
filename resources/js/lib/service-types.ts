import type { BadgeColor } from '@fluxui-dev/react';

import { type PlateName, plateClass } from '@/design/plates';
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
 * Each type's swatch is a plate from the portal's palette, not a Tailwind hue: the old enum's colour picked the
 * nearest plate (amber → persimmon-haze, green → aurora-field, cyan → low-tide, …). The label stays ink and the chip
 * only marks, so no colour carries information alone and none has to pass a text contrast. sage-horizon stays free
 * for the board (DESIGN.md).
 */
export const serviceTypePlate: Record<ServiceType, PlateName> = {
    alby: 'persimmon-haze',
    btcpay_server: 'aurora-field',
    electrum_fulcrum_server: 'low-tide',
    lnbits_server: 'indigo-hour',
    mempool: 'fuji-morning',
    nostr_blossom_server: 'shrine-gate',
    nostr_client: 'red-horizon',
    nostr_relay_server: 'plum-ember',
    pkarr_dns_server: 'autumn-ridge',
    other: 'snow-country',
};

/** A 12px plate chip for a service type, beside its label. */
export function serviceTypeSwatch(value: ServiceType) {
    return `plate ${plateClass[serviceTypePlate[value]]} size-3 shrink-0 rounded-[3px]`;
}

export function serviceType(value: ServiceType) {
    return serviceTypes.find((type) => type.value === value) ?? serviceTypes[serviceTypes.length - 1];
}
