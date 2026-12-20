// Adapted from DarlingLucia v2.4.19 and yotikz v2.13 barriers.rs (GPL-3.0).
// Only initialize an actual shared allocation discarded directly into shader use.
// Keep one immutable source per device lifetime, independent of render resolution.
use super::*;
use windows::Win32::Graphics::Direct3D12::*;

const ZERO_TEXELS: u64 = 2 << 20;

fn zero_boxes(height: u32, depth: u32, pitch: u32) -> impl Iterator<Item = [u32; 4]> {
    let slice = u64::from(height) * u64::from(pitch);
    let (rows, slices) = if slice <= ZERO_TEXELS {
        (height, ZERO_TEXELS / slice.max(1))
    } else {
        ((ZERO_TEXELS / u64::from(pitch)) as u32, 1)
    };
    (0..depth).step_by(slices as usize).flat_map(move |z| {
        (0..height)
            .step_by(rows as usize)
            .map(move |y| [y, z, rows.min(height - y), depth.min(z + slices as u32) - z])
    })
}

pub(super) fn eligible(t: &Texture) -> bool {
    t.flags & BARRIER_FLAG_DISCARD != 0
        && t.layout[0] == LAYOUT_UNDEFINED
        && matches!(
            t.layout[1],
            LAYOUT_GENERIC_READ | LAYOUT_DIRECT_GENERIC_READ | LAYOUT_UNORDERED_ACCESS | 21 | 22
        )
        && t.sync[1] != SYNC_NONE
        && t.sync.iter().all(|s| s & SYNC_SPLIT == 0)
        && t.access[1] != ACCESS_NO_ACCESS
}

pub(super) fn initialize(list: &HostList, read: &Read) {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    static SOURCE: std::sync::OnceLock<Option<ID3D12Resource>> = std::sync::OnceLock::new();
    if !*ENABLED.get_or_init(|| std::env::var("ZARL_ZERO_DISCARDS").as_deref() != Ok("0")) {
        return;
    }
    let Some(host) = crate::host::host() else {
        return;
    };
    for (i, (at, t, _)) in read.statements().enumerate() {
        let copy = &read.copies[at];
        if !copy.pooled || !eligible(t) || copy.shape()[2] != 1 {
            continue;
        }
        // A later transition could have changed this range's final layout.
        if read.textures[i + 1..]
            .iter()
            .any(|other| other.resource == t.resource && subresources_overlap(t.sub, other.sub))
        {
            continue;
        }
        let texture = &copy.texture;
        // SAFETY: the list holds this texture through submission.
        let desc = unsafe { texture.GetDesc() };
        let rw =
            D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET | D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS;
        if desc.SampleDesc.Count != 1
            || desc.Flags.0 & rw.0 == 0
            || desc.Flags.0 & D3D12_RESOURCE_FLAG_ALLOW_DEPTH_STENCIL.0 != 0
        {
            continue;
        }
        let Some(zeros) =
            SOURCE.get_or_init(|| host.uav_buffer(crate::hostmem::Pool::Copies, ZERO_TEXELS))
        else {
            return;
        };
        list.flush_pending_barriers();
        list.note_gpu_barrier_work();
        let [before, after] = around(texture, t.sub, t.layout[1], ACCESS_COPY_DEST);
        record(&list.list7, &[], &[before]);
        let shape = copy.shape();
        for index in 0..shape[0] * shape[1] {
            if !subresource_in_range(shape, t.sub, index) {
                continue;
            }
            let mut fp = D3D12_PLACED_SUBRESOURCE_FOOTPRINT::default();
            // SAFETY: a single valid index and space for one footprint.
            unsafe {
                host.device.GetCopyableFootprints(
                    &desc,
                    index,
                    1,
                    0,
                    Some(&mut fp),
                    None,
                    None,
                    None,
                )
            };
            let f = fp.Footprint;
            if f.RowPitch == 0 || u64::from(f.RowPitch) > ZERO_TEXELS || f.Height == 0 {
                continue;
            }
            let to = D3D12_TEXTURE_COPY_LOCATION {
                // SAFETY: borrowed for the command only, held by the list.
                pResource: unsafe { std::mem::transmute_copy(texture) },
                Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
                Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                    SubresourceIndex: index,
                },
            };
            for [y, z, height, depth] in zero_boxes(f.Height, f.Depth, f.RowPitch) {
                let from = D3D12_TEXTURE_COPY_LOCATION {
                    // SAFETY: the static source remains live across all submissions.
                    pResource: unsafe { std::mem::transmute_copy(zeros) },
                    Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
                    Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                        PlacedFootprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                            Offset: 0,
                            Footprint: D3D12_SUBRESOURCE_FOOTPRINT {
                                Height: height,
                                Depth: depth,
                                ..f
                            },
                        },
                    },
                };
                // SAFETY: complete rows of this mip, bounded by the source capacity.
                unsafe { list.list7.CopyTextureRegion(&to, 0, y, z, &from, None) };
            }
        }
        record(&list.list7, &[], &[after]);
        crate::overlay::bench::INITIALIZED.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        static FIRST: std::sync::Once = std::sync::Once::new();
        FIRST.call_once(|| {
            tracing::info!("ZARL: initialized a discarded shared texture before shader use")
        });
    }
}

#[test]
fn bounded_copies_cover_volume_and_large_mips() {
    for (h, d, p) in [(2160, 1, 30720), (256, 65, 1024), (15, 3, 256), (1, 1, 256)] {
        let mut rows = 0;
        for [y, z, height, depth] in zero_boxes(h, d, p) {
            assert_eq!(z * h + y, rows);
            assert!(u64::from(height) * u64::from(depth) * u64::from(p) <= ZERO_TEXELS);
            rows += height * depth;
        }
        assert_eq!(rows, h * d);
    }
}

#[test]
fn discard_requires_an_unsplit_shader_transition() {
    let mut t = Texture {
        resource: std::ptr::null_mut(),
        layout: [LAYOUT_UNDEFINED, LAYOUT_GENERIC_READ],
        flags: BARRIER_FLAG_DISCARD,
        sync: [SYNC_NONE, SYNC_ALL],
        access: [ACCESS_NO_ACCESS, ACCESS_SHADER_RESOURCE],
        sub: WHOLE,
    };
    assert!(eligible(&t));
    t.flags = 0;
    assert!(!eligible(&t));
    t.flags = BARRIER_FLAG_DISCARD;
    t.layout[1] = LAYOUT_RENDER_TARGET;
    assert!(!eligible(&t));
    t.layout[1] = LAYOUT_UNORDERED_ACCESS;
    t.sync[1] = SYNC_SPLIT;
    assert!(!eligible(&t));
}
