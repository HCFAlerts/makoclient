use super::*;
use crate::chunk::ChunkColumn;
use blocks::Blocks;
use blocks::id_of;
use climate::ALL_BIOMES;
use climate::Gen;
use shape::Region;

#[test]
#[ignore]
fn print_biome_map() {
    let terrain = TerrainV2::new(7);
    let letter = |id: u8| match id {
        0 => '.',
        24 => ' ',
        10 => ':',
        1 => 'p',
        2 | 17 => 'd',
        3 | 34 => 'M',
        4 | 18 => 'f',
        5 | 19 => 't',
        6 => 's',
        7 | 11 => '~',
        12 | 13 => 'i',
        14 => '@',
        16 | 25 | 26 => 'b',
        21 | 22 => 'J',
        23 => 'j',
        27 | 28 => 'B',
        29 => 'R',
        30 | 31 => 'T',
        35 | 36 => 'a',
        _ => '?',
    };
    let mut counts = std::collections::BTreeMap::new();
    for row in -40..40 {
        let line: String = (-100..100)
            .map(|col| {
                let id = terrain.biome_at(col * 32, row * 32);
                *counts.entry(id).or_insert(0u32) += 1;
                letter(id)
            })
            .collect();
        println!("{line}");
    }
    println!("{counts:?}");
}

fn count(column: &ChunkColumn, id: u16) -> usize {
    let mut found = 0;
    for y in 0..256 {
        for z in 0..16 {
            for x in 0..16 {
                if id_of(column.get(column.cx() * 16 + x, y, column.cz() * 16 + z)) == id {
                    found += 1;
                }
            }
        }
    }
    found
}

fn hash(column: &ChunkColumn) -> u64 {
    let mut hash = 0xCBF2_9CE4_8422_2325u64;
    for y in 0..256 {
        for z in 0..16 {
            for x in 0..16 {
                let state = column.get(column.cx() * 16 + x, y, column.cz() * 16 + z);
                hash = (hash ^ u64::from(state)).wrapping_mul(0x100_0000_01B3);
            }
        }
    }
    hash
}

#[test]
fn the_same_seed_gives_the_same_chunks_and_other_seeds_differ() {
    let a = TerrainV2::new(41);
    let b = TerrainV2::new(41);
    let c = TerrainV2::new(42);
    for (cx, cz) in [(0, 0), (5, -3), (-9, 7)] {
        assert_eq!(hash(&a.chunk(cx, cz)), hash(&b.chunk(cx, cz)));
        assert_eq!(a.biomes(cx, cz), b.biomes(cx, cz));
    }
    assert_ne!(hash(&a.chunk(2, 2)), hash(&c.chunk(2, 2)));
    assert_eq!(a.spawn_pos(), b.spawn_pos());
}

#[test]
fn every_generated_biome_is_a_known_vanilla_id() {
    let terrain = TerrainV2::new(5);
    let mut seen = std::collections::BTreeSet::new();
    for cz in -60..60 {
        for cx in -60..60 {
            seen.insert(terrain.biome_at(cx * 16 + 8, cz * 16 + 8));
        }
    }
    assert!(seen.len() >= 18, "only {} biomes appear", seen.len());
    assert!(seen.iter().all(|id| ALL_BIOMES.contains(id)));
}

#[test]
fn bedrock_floor_and_sea_level_hold() {
    let terrain = TerrainV2::new(9);
    for (cx, cz) in [(0, 0), (-4, 6), (12, 3)] {
        let column = terrain.chunk(cx, cz);
        let (x, z) = (cx * 16 + 3, cz * 16 + 5);
        assert_eq!(id_of(column.get(x, 0, z)), 7);
        assert_eq!(id_of(column.get(x, 255, z)), 0);
        let mut bedrock = [0usize; 6];
        for y in 0..6 {
            for lz in 0..16 {
                for lx in 0..16 {
                    if id_of(column.get(cx * 16 + lx, y, cz * 16 + lz)) == 7 {
                        bedrock[y as usize] += 1;
                    }
                }
            }
        }
        assert_eq!(bedrock[0], 256);
        assert!(bedrock[1] > bedrock[3] && bedrock[3] > bedrock[5]);
        assert_eq!(bedrock[5], 0);
    }
}

#[test]
fn ore_counts_per_chunk_stay_in_the_published_ranges() {
    let terrain = TerrainV2::new(77);
    let mut totals = [0usize; 6];
    let mut chunks = 0;
    for cz in 0..4 {
        for cx in 0..5 {
            let column = terrain.chunk(cx * 3, cz * 3);
            for (slot, id) in [16, 15, 14, 73, 56, 21].into_iter().enumerate() {
                totals[slot] += count(&column, id);
            }
            chunks += 1;
        }
    }
    let average = |slot: usize| totals[slot] as f32 / chunks as f32;
    let (coal, iron, gold, redstone, diamond, lapis) = (
        average(0),
        average(1),
        average(2),
        average(3),
        average(4),
        average(5),
    );
    assert!((60.0..=340.0).contains(&coal), "coal {coal}");
    assert!((40.0..=180.0).contains(&iron), "iron {iron}");
    assert!((2.0..=18.0).contains(&gold), "gold {gold}");
    assert!((6.0..=64.0).contains(&redstone), "redstone {redstone}");
    assert!((1.0..=8.0).contains(&diamond), "diamond {diamond}");
    assert!((1.0..=7.0).contains(&lapis), "lapis {lapis}");
}

fn top_of(column: &ChunkColumn, lx: i32, lz: i32) -> i32 {
    (0..200)
        .rev()
        .find(|&y| column.get(column.cx() * 16 + lx, y, column.cz() * 16 + lz) != 0)
        .unwrap_or(0)
}

fn chunks_in(terrain: &TerrainV2, biome: u8, wanted: usize) -> Vec<(i32, i32)> {
    let mut found = Vec::new();
    for ring in 0..90i32 {
        for cz in -ring..=ring {
            for cx in -ring..=ring {
                if cx.abs().max(cz.abs()) != ring || found.len() >= wanted {
                    continue;
                }
                let inside = [(0, 0), (20, 0), (-20, 0), (0, 20), (0, -20)]
                    .iter()
                    .all(|(dx, dz)| terrain.biome_at(cx * 16 + 8 + dx, cz * 16 + 8 + dz) == biome);
                if inside {
                    found.push((cx, cz));
                }
            }
        }
    }
    found
}

#[test]
fn caves_and_tall_hills_exist() {
    let terrain = TerrainV2::new(1);
    let mut caves = 0usize;
    let mut chunks = 0usize;
    for cz in 0..3 {
        for cx in 0..4 {
            let column = terrain.chunk(cx * 2, cz * 2);
            chunks += 1;
            for y in 8..50 {
                for lz in 0..16 {
                    for lx in 0..16 {
                        if column.get(cx * 32 + lx, y, cz * 32 + lz) == 0 {
                            caves += 1;
                        }
                    }
                }
            }
        }
    }
    let air = caves / chunks;
    assert!((150..2500).contains(&air), "cave air per chunk {air}");
    let tallest = chunks_in(&terrain, 3, 5)
        .into_iter()
        .map(|(cx, cz)| {
            let column = terrain.chunk(cx, cz);
            (0..16)
                .step_by(3)
                .flat_map(|lz| (0..16).step_by(3).map(move |lx| (lx, lz)))
                .map(|(lx, lz)| top_of(&column, lx, lz))
                .max()
                .unwrap_or(0)
        })
        .max()
        .unwrap_or(0);
    assert!(tallest >= 90, "tallest hill {tallest}");
}

#[test]
fn neighbouring_regions_agree_on_the_ground() {
    let g = Gen::new(11);
    for (cx, cz) in [(0, 0), (7, -4), (-13, 9)] {
        let here = Region::new(&g, cx, cz);
        let east = Region::new(&g, cx + 1, cz);
        let mut blocks = Blocks::new(cx + 1, cz);
        let tops = east.fill(&mut blocks);
        for lz in 0..16 {
            for lx in 0..16 {
                let (x, z) = ((cx + 1) * 16 + lx, cz * 16 + lz);
                let expected = i32::from(tops[(lz * 16 + lx) as usize]);
                assert_eq!(here.top_at(x, z), Some(expected).filter(|&t| t >= 0));
            }
        }
    }
}

#[test]
fn each_biome_grows_its_own_blocks() {
    let terrain = TerrainV2::new(3);
    let present = |biome: u8, ids: &[u16], wanted: usize| {
        let spots = chunks_in(&terrain, biome, wanted);
        assert!(!spots.is_empty(), "no chunk of biome {biome}");
        let columns: Vec<_> = spots
            .iter()
            .map(|&(cx, cz)| terrain.chunk(cx, cz))
            .collect();
        for &id in ids {
            let total: usize = columns.iter().map(|c| count(c, id)).sum();
            assert!(total > 0, "biome {biome} has no block {id}");
        }
    };
    present(4, &[2, 3, 17, 18, 31], 2);
    present(12, &[78, 2], 2);
    present(21, &[17, 18, 106], 2);
    present(2, &[12, 24], 2);
    present(29, &[162, 161], 2);
    present(35, &[162, 161], 5);
    present(5, &[17, 18, 31], 2);
    present(6, &[9], 2);
}

#[test]
fn trees_cross_chunk_borders_without_seams() {
    let terrain = TerrainV2::new(8);
    let mut crossings = 0;
    for (cx, cz) in chunks_in(&terrain, 4, 8) {
        let here = terrain.chunk(cx, cz);
        let east = terrain.chunk(cx + 1, cz);
        for y in 60..140 {
            for z in 0..16 {
                let x = (cx + 1) * 16;
                if id_of(here.get(x - 1, y, cz * 16 + z)) == 18
                    && id_of(east.get(x, y, cz * 16 + z)) == 18
                {
                    crossings += 1;
                }
            }
        }
    }
    assert!(
        crossings > 10,
        "only {crossings} leaf blocks continue over a border"
    );
}

#[test]
fn the_default_terrain_is_version_two_and_version_one_stays_selectable() {
    use crate::overworld::{GENERATOR_VERSION, Terrain};
    assert_eq!(GENERATOR_VERSION, 2);
    assert_eq!(Terrain::new(5).generator(), 2);
    assert_eq!(Terrain::with_generator(5, 1).generator(), 1);
    assert_ne!(
        hash(&Terrain::with_generator(5, 1).chunk(1, 1)),
        hash(&Terrain::with_generator(5, 2).chunk(1, 1))
    );
}

#[test]
fn version_one_through_the_selector_matches_the_pinned_hashes() {
    use crate::overworld::Terrain;
    let terrain = Terrain::with_generator(12345, 1);
    let hashes: Vec<u64> = [(0, 0), (3, -2), (-7, 5), (11, 11)]
        .iter()
        .map(|&(cx, cz)| hash(&terrain.chunk(cx, cz)))
        .collect();
    assert_eq!(
        hashes,
        vec![
            16_160_291_417_697_696_229,
            11_997_549_237_628_558_329,
            8_531_814_124_535_647_912,
            6_521_313_317_797_696_421,
        ]
    );
    assert!(terrain.biomes(0, 0).is_none());
}

#[test]
fn version_two_through_the_selector_matches_the_pinned_hashes() {
    use crate::overworld::Terrain;
    let terrain = Terrain::with_generator(12345, 2);
    let hashes: Vec<u64> = [(0, 0), (3, -2), (-7, 5), (11, 11)]
        .iter()
        .map(|&(cx, cz)| hash(&terrain.chunk(cx, cz)))
        .collect();
    assert_eq!(
        hashes,
        vec![
            10_869_922_023_091_250_265,
            12_947_369_116_309_495_959,
            3_478_979_378_549_522_375,
            15_332_129_782_175_633_534,
        ]
    );
}

#[test]
fn tree_blocks_do_not_depend_on_generation_order_and_trees_are_never_cut() {
    let terrain = TerrainV2::new(8);
    let (bx, bz) = chunks_in(&terrain, 4, 1)[0];
    let spots: Vec<(i32, i32)> = (0..4)
        .flat_map(|z| (0..4).map(move |x| (bx + x, bz + z)))
        .collect();
    let forward: Vec<ChunkColumn> = spots.iter().map(|&(x, z)| terrain.chunk(x, z)).collect();
    let backward: Vec<ChunkColumn> = spots
        .iter()
        .rev()
        .map(|&(x, z)| terrain.chunk(x, z))
        .collect();
    for (a, b) in forward.iter().zip(backward.iter().rev()) {
        assert_eq!(hash(a), hash(b));
    }
    let get = |x: i32, y: i32, z: i32| {
        let (cx, cz) = (x.div_euclid(16), z.div_euclid(16));
        forward
            .iter()
            .find(|c| c.cx() == cx && c.cz() == cz)
            .map_or(0, |c| c.get(x, y, z))
    };
    let (x0, z0) = (bx * 16 + 12, bz * 16 + 12);
    let mut leaves = 0;
    for z in z0..z0 + 40 {
        for x in x0..x0 + 40 {
            for y in 60..140 {
                if id_of(get(x, y, z)) != 18 {
                    continue;
                }
                leaves += 1;
                let supported = (-6..=6).any(|dz| {
                    (-6..=6).any(|dx| (-12..=0).any(|dy| id_of(get(x + dx, y + dy, z + dz)) == 17))
                });
                assert!(supported, "leaf at {x} {y} {z} has no trunk");
            }
        }
    }
    assert!(leaves > 20, "{leaves} leaves");
}

#[test]
fn small_surface_holes_from_the_carver_open_into_caves() {
    let salt = 0;
    let g = Gen::new(salt);
    let span = 6i32;
    let mut plain = std::collections::HashMap::new();
    let mut carved = std::collections::HashMap::new();
    for cz in -span..span {
        for cx in -span..span {
            let biomes = super::biome_map(&g, cx, cz);
            let region = Region::new(&g, cx, cz);
            let mut blocks = Blocks::new(cx, cz);
            let tops = region.fill(&mut blocks);
            surface::apply(&g, &mut blocks, &biomes, &tops);
            let mut cut = Blocks::new(cx, cz);
            let tops = region.fill(&mut cut);
            surface::apply(&g, &mut cut, &biomes, &tops);
            carve::carve(salt, &mut cut);
            plain.insert((cx, cz), blocks);
            carved.insert((cx, cz), cut);
        }
    }
    let at = |m: &std::collections::HashMap<(i32, i32), Blocks>, x: i32, y: i32, z: i32| {
        m.get(&(x.div_euclid(16), z.div_euclid(16)))
            .map_or(1, |b| b.get(x, y, z))
    };
    let top = |m: &std::collections::HashMap<(i32, i32), Blocks>, x: i32, z: i32| {
        (0..256).rev().find(|&y| at(m, x, y, z) != 0).unwrap_or(0)
    };
    let lo = -span * 16 + 1;
    let hi = span * 16 - 1;
    let mut pits = 0;
    for z in lo..hi {
        for x in lo..hi {
            let h = top(&carved, x, z);
            if h == top(&plain, x, z) {
                continue;
            }
            let walls = [(1, 0), (-1, 0), (0, 1), (0, -1)]
                .iter()
                .filter(|(dx, dz)| top(&carved, x + dx, z + dz) >= h + 2)
                .count();
            if walls < 3 {
                continue;
            }
            pits += 1;
            let mut seen = std::collections::HashSet::new();
            let mut stack = vec![[x, h + 1, z]];
            while let Some(p) = stack.pop() {
                if seen.len() > 200 || !seen.insert(p) {
                    continue;
                }
                for d in [
                    [1, 0, 0],
                    [-1, 0, 0],
                    [0, 1, 0],
                    [0, -1, 0],
                    [0, 0, 1],
                    [0, 0, -1],
                ] {
                    let n = [p[0] + d[0], p[1] + d[1], p[2] + d[2]];
                    if (n[0] - x).abs() > 12 || (n[2] - z).abs() > 12 || n[1] < 1 {
                        continue;
                    }
                    if at(&carved, n[0], n[1], n[2]) == 0 && at(&plain, n[0], n[1], n[2]) != 0 {
                        stack.push(n);
                    }
                }
            }
            assert!(seen.len() >= 12, "closed pit at {x} {z}");
        }
    }
    assert!(pits > 0);
}

#[test]
fn far_tree_crowns_stand_where_the_generator_puts_trees() {
    let terrain = TerrainV2::new(crate::legacy_terrain::LegacyTerrain::new(1_808_009).salt());
    let (mut hits, mut crowns_seen, mut real_trees) = (0, 0, 0);
    for i in 0..24 {
        let (cx, cz) = (i * 7 - 90, i * 5 - 40);
        let column = terrain.chunk(cx, cz);
        let mut tops = std::collections::HashMap::new();
        for dz in -1..=1 {
            for dx in -1..=1 {
                for crown in terrain.crowns(cx + dx, cz + dz) {
                    let top = tops.entry((crown.x, crown.z)).or_insert(crown.top);
                    *top = (*top).max(crown.top);
                }
            }
        }
        for lz in 0..16 {
            for lx in 0..16 {
                let (x, z) = (cx * 16 + lx, cz * 16 + lz);
                let top = (0..256)
                    .rev()
                    .find(|&y| column.get(x, y, z) != 0)
                    .unwrap_or(0);
                let wood = matches!(id_of(column.get(x, top, z)), 17 | 18 | 161 | 162);
                real_trees += usize::from(wood);
                if tops.contains_key(&(x, z)) {
                    crowns_seen += 1;
                    hits += usize::from(wood);
                }
            }
        }
    }
    assert!(real_trees > 200, "{real_trees}");
    assert!(hits * 10 >= crowns_seen * 7, "{hits} of {crowns_seen}");
    assert!(hits * 10 >= real_trees * 7, "{hits} of {real_trees}");
}

#[test]
fn forest_cover_is_dense_in_forests_and_thin_on_plains() {
    use climate::{DESERT, FOREST, PLAINS};
    let forest = super::forest(FOREST).unwrap();
    let plains = super::forest(PLAINS).unwrap();
    assert!(forest.cover > 0.7 && forest.cover < 1.0, "{forest:?}");
    assert!(plains.cover < 0.1, "{plains:?}");
    assert!(super::forest(DESERT).is_none());
    assert_eq!(forest.state >> 4, 18);
}

#[test]
#[ignore]
fn far_surface_error_and_cost() {
    let terrain = TerrainV2::new(crate::legacy_terrain::LegacyTerrain::new(1_808_009).salt());
    let g = Gen::new(terrain.salt);
    let mut errors = Vec::new();
    let mut tree_cols = 0;
    let mut total = 0;
    for i in 0..60 {
        let (cx, cz) = (i * 7 - 200, i * 13 - 300);
        let column = terrain.chunk(cx, cz);
        for lz in 0..16 {
            for lx in 0..16 {
                let (x, z) = (cx * 16 + lx, cz * 16 + lz);
                let s = terrain.surface(x, z);
                let mut top = 255;
                while top > 0 {
                    let id = id_of(column.get(x, top, z));
                    if id != 0
                        && !matches!(id, 8 | 9 | 18 | 161 | 17 | 162 | 106 | 78)
                        && !blocks::is_plant(id)
                    {
                        break;
                    }
                    top -= 1;
                }
                let mut any = 255;
                while any > 0 && column.get(x, any, z) == 0 {
                    any -= 1;
                }
                if matches!(id_of(column.get(x, any, z)), 18 | 161 | 17 | 162) {
                    tree_cols += 1;
                }
                total += 1;
                errors.push((s.height - top).abs());
            }
        }
    }
    errors.sort_unstable();
    let mean = errors.iter().sum::<i32>() as f64 / errors.len() as f64;
    println!(
        "height error mean {mean:.2} median {} p90 {} p99 {} max {}; tree columns {tree_cols}/{total}",
        errors[errors.len() / 2],
        errors[errors.len() * 9 / 10],
        errors[errors.len() * 99 / 100],
        errors[errors.len() - 1]
    );
    let t = std::time::Instant::now();
    let mut sink = 0i64;
    for i in 0..100_000 {
        sink += i64::from(terrain.surface(i * 37, i * 11).height);
    }
    println!(
        "surface {:.2} us",
        t.elapsed().as_secs_f64() * 1e6 / 100_000.0
    );
    let t = std::time::Instant::now();
    for i in 0..100_000 {
        sink += i64::from(g.biome((i * 37) as f32, (i * 11) as f32));
    }
    println!(
        "biome {:.2} us",
        t.elapsed().as_secs_f64() * 1e6 / 100_000.0
    );
    let t = std::time::Instant::now();
    for i in 0..200 {
        sink += terrain.crowns(i * 3 - 300, i - 100).len() as i64;
    }
    println!(
        "crowns {:.3} ms per chunk",
        t.elapsed().as_secs_f64() * 1e3 / 200.0
    );
    let t = std::time::Instant::now();
    for i in 0..50 {
        sink += i64::from(terrain.chunk(i, 9).cx());
    }
    println!(
        "chunk {:.2} ms {sink}",
        t.elapsed().as_secs_f64() * 1e3 / 50.0
    );
}
