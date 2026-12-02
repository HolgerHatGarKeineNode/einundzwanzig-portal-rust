import 'leaflet/dist/leaflet.css';

import { type ReactNode, useEffect, useRef, useState } from 'react';

import markerUrl from '@/../images/btc_marker.png';
import { Plate } from '@/components/plate';
import { cx } from '@/lib/cx';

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
export function LeafletMap({ center, zoom, markers, className, still = false, label }: Props) {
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
                <LoadedMap leaflet={leaflet} center={center} zoom={zoom} markers={markers} still={still} />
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
}: Pick<Props, 'center' | 'zoom' | 'markers' | 'still'> & { leaflet: Leaflet }) {
    const { MapContainer, TileLayer, Marker, Popup } = RL;
    const active = useRef(
        L.icon({ iconUrl: markerUrl, iconSize: [32, 32], iconAnchor: [16, 32], popupAnchor: [0, -32] }),
    ).current;
    const muted = useRef(
        L.divIcon({
            className: 'meetup-marker-muted',
            html: `<img src="${markerUrl}" alt="">`,
            iconSize: [20, 20],
            iconAnchor: [10, 20],
            popupAnchor: [0, -20],
        }),
    ).current;

    return (
        <MapContainer
            center={[center.latitude, center.longitude]}
            zoom={zoom}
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
            {markers.map((marker) => (
                <Marker
                    key={marker.id}
                    position={[marker.latitude, marker.longitude]}
                    icon={marker.muted ? muted : active}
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
            ))}
        </MapContainer>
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
