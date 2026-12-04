import 'leaflet/dist/leaflet.css';
import 'leaflet.markercluster/dist/MarkerCluster.css';

import { type ReactNode, useEffect, useRef, useState } from 'react';

import markerUrl from '@/../images/btc_marker.png';
import { Plate } from '@/components/plate';
import { cx } from '@/lib/cx';
import { useTranslator } from '@/lib/translation';

export type MapMarker = {
    id: number | string;
    latitude: number;
    longitude: number;
    /** The marker's accessible name and tooltip. */
    title: string;
    /** Inactive meetups get the small grey marker of the old map. */
    muted?: boolean;
    popup?: ReactNode;
};

type Props = {
    center: { latitude: number; longitude: number };
    zoom: number;
    markers: MapMarker[];
    /** Height utilities for the frame; the plate shows through until the tiles arrive. */
    className?: string;
    /** A static map for orientation: no keyboard, no dragging, hidden from assistive tech (the old venue map). */
    still?: boolean;
    label: string;
    /**
     * Open framed on the markers (initial `bounds`, padded 24px) instead of the centre/zoom, which cut Germany off at
     * 375px. Set at creation rather than by a later fitBounds, so the first tiles requested are the ones shown.
     */
    fit?: boolean;
};

type Leaflet = {
    RL: typeof import('react-leaflet');
    L: typeof import('leaflet');
};

/**
 * The old Leaflet maps (meetups map, location map, venue map) as one React component: OpenStreetMap's German tile
 * server, the BTC marker, no wheel zoom except with Ctrl as before. Leaflet touches `window` on import, so it loads
 * after hydration; the server renders the frame with the map plate, which stays visible as the loading state.
 */
export function LeafletMap({ center, zoom, markers, className, still = false, label, fit = false }: Props) {
    const [leaflet, setLeaflet] = useState<Leaflet | null>(null);

    useEffect(() => {
        let alive = true;
        void Promise.all([import('react-leaflet'), import('leaflet')]).then(([RL, L]) => {
            if (alive) setLeaflet({ RL, L: (L as unknown as { default?: typeof import('leaflet') }).default ?? L });
        });
        return () => {
            alive = false;
        };
    }, []);

    return (
        <Plate
            domain="map"
            className={cx('relative isolate overflow-hidden rounded-plate shadow-plate', className)}
            role={still ? undefined : 'region'}
            aria-label={still ? undefined : label}
            inert={still}
        >
            {leaflet ? (
                <LoadedMap leaflet={leaflet} center={center} zoom={zoom} markers={markers} still={still} fit={fit} />
            ) : null}
        </Plate>
    );
}

function LoadedMap({
    leaflet: { RL, L },
    center,
    zoom,
    markers,
    still,
    fit,
}: Pick<Props, 'center' | 'zoom' | 'markers' | 'still' | 'fit'> & { leaflet: Leaflet }) {
    const { MapContainer, TileLayer, Marker, Popup } = RL;
    const icons = useRef({
        active: L.icon({ iconUrl: markerUrl, iconSize: [32, 32], iconAnchor: [16, 32], popupAnchor: [0, -32] }),
        muted: L.divIcon({
            className: 'meetup-marker-muted',
            html: `<img src="${markerUrl}" alt="">`,
            iconSize: [24, 24],
            iconAnchor: [12, 24],
            popupAnchor: [0, -24],
        }),
    }).current;
    const clustered = !still && markers.length > 1;
    const [selected, setSelected] = useState<MapMarker | null>(null);

    return (
        <MapContainer
            {...(fit && markers.length > 1
                ? {
                      bounds: L.latLngBounds(markers.map((marker) => [marker.latitude, marker.longitude])),
                      boundsOptions: { padding: [24, 24] as [number, number] },
                  }
                : { center: [center.latitude, center.longitude] as [number, number], zoom })}
            scrollWheelZoom={false}
            keyboard={!still}
            dragging={!still}
            zoomControl={!still}
            doubleClickZoom={!still}
            touchZoom={!still}
            boxZoom={!still}
            zoomAnimation={!still}
            attributionControl
            className="size-full bg-transparent"
        >
            <TileLayer
                url="https://tile.openstreetmap.de/{z}/{x}/{y}.png"
                minZoom={0}
                maxZoom={18}
                attribution='&copy; <a href="https://www.openstreetmap.org/copyright">OpenStreetMap</a> contributors'
            />
            {still ? null : <CtrlWheelZoom useMap={RL.useMap} />}
            {clustered ? (
                <ClusterLayer useMap={RL.useMap} L={L} markers={markers} icons={icons} onSelect={setSelected} />
            ) : (
                markers.map((marker) => (
                    <Marker
                        key={marker.id}
                        position={[marker.latitude, marker.longitude]}
                        icon={marker.muted ? icons.muted : icons.active}
                        title={marker.title}
                        alt={marker.title}
                        keyboard={!still}
                        interactive={!still}
                    >
                        {marker.popup ? (
                            <Popup maxWidth={288} minWidth={240} autoPanPadding={[16, 16]}>
                                {marker.popup}
                            </Popup>
                        ) : null}
                    </Marker>
                ))
            )}
            {clustered && selected?.popup ? (
                <Popup
                    key={selected.id}
                    position={[selected.latitude, selected.longitude]}
                    offset={[0, selected.muted ? -18 : -26]}
                    maxWidth={288}
                    minWidth={240}
                    autoPanPadding={[16, 16]}
                    eventHandlers={{ remove: () => setSelected(null) }}
                >
                    {selected.popup}
                </Popup>
            ) : null}
        </MapContainer>
    );
}

type Icons = { active: import('leaflet').Icon; muted: import('leaflet').DivIcon };

/**
 * Leaflet.markercluster (MIT): overlapping markers merge into one 44px count disc, which fixes the 2.5.8 target
 * spacing of the dense German map. The plugin extends a global `L`, so that is set before its import. Its markers are
 * imperative; a click lifts the marker into React state, and the popup renders as a react-leaflet `Popup`, so the
 * React popup content survives.
 */
function ClusterLayer({
    useMap,
    L,
    markers,
    icons,
    onSelect,
}: {
    useMap: Leaflet['RL']['useMap'];
    L: Leaflet['L'];
    markers: MapMarker[];
    icons: Icons;
    onSelect: (marker: MapMarker) => void;
}) {
    const { t } = useTranslator();
    const map = useMap();

    useEffect(() => {
        let alive = true;
        let group: import('leaflet').MarkerClusterGroup | null = null;
        (window as unknown as { L: Leaflet['L'] }).L = L;

        void import('leaflet.markercluster').then(() => {
            if (!alive) return;
            group = L.markerClusterGroup({
                showCoverageOnHover: false,
                maxClusterRadius: 72,
                iconCreateFunction: (cluster) => {
                    const count = cluster.getChildCount();
                    return L.divIcon({
                        className: 'map-cluster',
                        html: `<span class="sr-only">${t(':count meetups, zoom in', { count })}</span><span aria-hidden="true">${count}</span>`,
                        iconSize: L.point(44, 44),
                    });
                },
            });
            for (const marker of markers) {
                const layer = L.marker([marker.latitude, marker.longitude], {
                    icon: marker.muted ? icons.muted : icons.active,
                    title: marker.title,
                    alt: marker.title,
                });
                layer.on('click', () => onSelect(marker));
                group.addLayer(layer);
            }
            map.addLayer(group);
        });

        return () => {
            alive = false;
            if (group) map.removeLayer(group);
        };
    }, [map, L, markers, icons, onSelect]);

    return null;
}

/**
 * The zoom hint for the map's gesture: Ctrl + wheel on a mouse, two fingers on a touch screen. Inline spans, so it
 * fits inside the caller's paragraph or a band description.
 */
export function MapZoomHint() {
    const { t } = useTranslator();
    return (
        <>
            <span className="pointer-coarse:hidden">{t('Zoom = STRG+Scroll')}</span>
            <span className="hidden pointer-coarse:inline">{t('Zoom and pan with two fingers')}</span>
        </>
    );
}

/** "Zoom = STRG+Scroll": the wheel scrolls the page, Ctrl + wheel zooms the map, as on the old map. */
function CtrlWheelZoom({ useMap }: { useMap: Leaflet['RL']['useMap'] }) {
    const map = useMap();

    useEffect(() => {
        const container = map.getContainer();
        const onWheel = (event: WheelEvent) => {
            if (!event.ctrlKey) return;
            event.preventDefault();
            map.setZoom(map.getZoom() + (event.deltaY < 0 ? 1 : -1), { animate: true });
        };
        container.addEventListener('wheel', onWheel, { passive: false });
        return () => container.removeEventListener('wheel', onWheel);
    }, [map]);

    return null;
}
