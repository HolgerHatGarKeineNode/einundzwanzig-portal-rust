import { type Appearance, Radio, useAppearance } from '@fluxui-dev/react';

/** Light, dark or system, saved by Flux like `$flux.appearance` in the old portal. */
export function AppearanceSwitch() {
    const { appearance, setAppearance } = useAppearance();

    return (
        <Radio.Group<Appearance>
            variant="segmented"
            size="sm"
            aria-label="Darstellung"
            value={appearance}
            onValueChange={(value) => setAppearance(value)}
        >
            <Radio value="light">Hell</Radio>
            <Radio value="dark">Dunkel</Radio>
            <Radio value="system">System</Radio>
        </Radio.Group>
    );
}
