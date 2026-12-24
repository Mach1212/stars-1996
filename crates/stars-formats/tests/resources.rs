//! What is read out of the original. These tests need a copy of it, in the folder `STARS_REFERENCE`
//! names as for `tools/reference`, and check nothing without one.

use std::path::PathBuf;

use stars_formats::resources::{
    art::{self, EmblemSize, ShipSize},
    pack::Pack,
    read_dib, resources,
    window::{Class, MenuItem},
    Image, Name, RT_BITMAP,
};

fn original() -> Option<(Vec<u8>, Vec<u8>)> {
    let folder = PathBuf::from(std::env::var_os("STARS_REFERENCE")?);
    let read = |name| std::fs::read(folder.join(name)).expect("a copy of the original");
    Some((read("STARS.exe"), read("STARS!.HLP")))
}

fn pack() -> Option<Pack> {
    let (exe, help) = original()?;
    Some(Pack::from_original(&exe, help).expect("release 2.60i"))
}

fn bitmap(pack: &Pack, name: Name) -> Image {
    pack.bitmap(&name)
        .unwrap_or_else(|e| panic!("{name:?}: {e}"))
}

#[test]
fn a_pack_reads_back() {
    let Some(pack) = pack() else { return };
    let bytes = pack.to_bytes();
    assert_eq!(Pack::from_bytes(&bytes).expect("reads"), pack);
    assert!(Pack::from_bytes(&bytes[..bytes.len() - 1]).is_err());
}

#[test]
fn every_picture_of_the_catalogue_is_there() {
    let Some(pack) = pack() else { return };
    for (variable, which, _) in art::CATALOGUE {
        assert!(pack.bitmap(&which.name()).is_ok(), "{variable} ({which:?})");
    }
    // The program asks for it in mixed case and stores it in capitals.
    assert!(pack.bitmap(&Name::Text("CargoBmp".to_string())).is_ok());
}

/// Each kind of text by one whose number is known, which only comes out when its table is the right one.
#[test]
fn texts_have_their_numbers() {
    let Some(pack) = pack() else { return };
    assert_eq!(pack.string(0x227), "Version %d.%02d%c");
    assert!(pack
        .message(0x4e)
        .ends_with("completed its assigned orders."));
    assert!(pack.tutorial_page(0)[0].starts_with("Welcome to Stars!"));
    assert!(pack.tutorial_page(79).iter().any(|text| !text.is_empty()));
    assert!(pack.tutorial_page(80).is_empty());
}

#[test]
fn windows_and_menus_read() {
    let Some(pack) = pack() else { return };
    let production = pack.dialog(93).expect("the production dialog");
    let lists = production.controls.iter();
    assert_eq!(lists.filter(|c| c.class == Class::ListBox).count(), 2);
    let menu = pack.menu().expect("the menu");
    assert_eq!(menu.len(), 6);
    assert!(matches!(&menu[0], MenuItem::Popup { text, .. } if text == "&File"));
    let cursor = pack.cursor(&Name::Text("ScannerCur".to_string()));
    let cursor = cursor.expect("the map's pointer");
    assert_eq!((cursor.image.width, cursor.image.height), (32, 32));
}

/// The three colour depths the game uses all decode, and to the same pixels an
/// independent decoder gets.
#[test]
fn every_colour_depth_decodes() {
    let Some(pack) = pack() else { return };

    // Eight bits a pixel, with a 256-entry palette.
    let races = bitmap(&pack, Name::Id(133));
    assert_eq!((races.width, races.height), (256, 128));
    assert_eq!(races.pixel(40, 10), Some((225, 225, 225, 255)));
    assert_eq!(races.pixel(255, 127), Some((0, 63, 0, 255)));
    assert_eq!(races.pixel(256, 0), None, "off the right-hand edge");

    // Four bits a pixel.
    let cargo = bitmap(&pack, Name::Text("CargoBmp".to_string()));
    assert_eq!((cargo.width, cargo.height), (8, 8));
    assert_eq!(cargo.pixel(0, 0), Some((192, 192, 192, 255)));

    // One bit a pixel: the strip of glyphs the victory report blits.
    let mono = bitmap(&pack, Name::Id(199));
    assert_eq!((mono.width, mono.height), (15, 84));
    assert_eq!(mono.pixel(0, 0), Some((0, 0, 0, 255)));
    assert_eq!(mono.pixel(7, 3), Some((255, 255, 255, 255)));

    // Everything comes back opaque; these carry no alpha and are blitted with
    // `SRCCOPY`.
    assert!(races.pixels.chunks(4).all(|p| p[3] == 0xff));
}

/// Every bitmap in the executable decodes, and to the size its header claims.
#[test]
fn all_thirty_eight_decode() {
    let Some((exe, _)) = original() else { return };
    let mut seen = 0;
    for resource in resources(&exe).expect("a resource table") {
        if resource.kind != Name::Id(RT_BITMAP) {
            continue;
        }
        let data = resource.data(&exe).expect("its bytes");
        let image = read_dib(data).unwrap_or_else(|e| panic!("{:?}: {e}", resource.name));
        assert_eq!(
            image.pixels.len(),
            (image.width * image.height * 4) as usize
        );
        seen += 1;
    }
    assert_eq!(seen, 38);
}

/// The race emblems tile the way `DibBlt` says: eight across, four down, and
/// all thirty-two of them have something in them.
#[test]
fn the_race_emblems_tile_eight_across() {
    let Some(pack) = pack() else { return };
    let sheet = bitmap(&pack, Name::Id(133));

    assert_eq!(
        art::emblem(0, EmblemSize::Large),
        Some(art::Cell {
            resource: 133,
            x: 0,
            y: 0,
            width: 32,
            height: 32
        })
    );
    // Emblem 8 is the start of the second row, not the second column.
    let ninth = art::emblem(8, EmblemSize::Large).expect("emblem 8");
    assert_eq!((ninth.x, ninth.y), (0, 32));
    assert_eq!(art::emblem(art::EMBLEMS, EmblemSize::Large), None);

    for logo in 0..art::EMBLEMS {
        let cell = art::emblem(logo, EmblemSize::Large).expect("a cell");
        let picture = sheet
            .crop(cell.x, cell.y, cell.width, cell.height)
            .unwrap_or_else(|| panic!("emblem {logo} is inside the sheet"));
        assert!(
            picture.pixels.chunks(4).any(|p| p[..3] != [0, 0, 0]),
            "emblem {logo} is not blank"
        );
    }

    // The same emblems again at two smaller sizes.
    for (size, side, id) in [(EmblemSize::Medium, 16, 80), (EmblemSize::Small, 8, 79)] {
        let sheet = bitmap(&pack, Name::Id(id));
        let cell = art::emblem(31, size).expect("the last emblem");
        assert_eq!(cell.resource, id);
        assert_eq!((cell.width, cell.height), (side, side));
        assert!(sheet.crop(cell.x, cell.y, side, side).is_some());
    }
}

/// The empty-slot pictures: bitmap 119, twenty-one cells eight to a row,
/// one per mask `IEmptyBmpFromGrhst` knows, and the Combo cell for any
/// other — including the four whose table entries are byte-swapped.
#[test]
fn the_empty_slot_pictures_follow_the_mask_table() {
    let engine = art::empty_slot(0x0001);
    assert_eq!((engine.resource, engine.x, engine.y), (119, 64, 0));
    let bomb = art::empty_slot(0x0040);
    assert_eq!((bomb.x, bomb.y), (0, 64), "index 8 starts the second row");
    let shield_elect_mech = art::empty_slot(0x1804);
    assert_eq!((shield_elect_mech.x, shield_elect_mech.y), (256, 128));
    for swapped in [0x0800u16, 0x1000, 0x0a00, 0x1900] {
        let cell = art::empty_slot(swapped);
        assert_eq!((cell.x, cell.y), (0, 0), "{swapped:#06x} wears Combo");
    }
    assert_eq!(art::EMPTY_SLOT_MASKS[16], 0x000a);

    let Some(pack) = pack() else { return };
    let picture = bitmap(&pack, Name::Id(art::EMPTY_SLOT_SHEET));
    assert_eq!((picture.width, picture.height), (576, 192));
    for mask in art::EMPTY_SLOT_MASKS {
        let cell = art::empty_slot(mask);
        assert!(
            picture.crop(cell.x, cell.y, 64, 64).is_some(),
            "{mask:#06x}"
        );
    }
}

/// The colour-table entry `FGetSystemColors` overwrites in the toolbar is
/// the magenta its background is keyed with, and recolouring it takes
/// every one of those pixels with it.
#[test]
fn the_toolbars_keyed_entry_is_the_magenta_one() {
    let Some(pack) = pack() else { return };
    let (id, entry) = art::SYSTEM_COLOURED[0];
    assert_eq!(id, 178);
    let plain = bitmap(&pack, Name::Id(id));
    let magenta = (0..plain.height)
        .flat_map(|y| (0..plain.width).map(move |x| (x, y)))
        .filter(|&(x, y)| plain.pixel(x, y).map(|(r, g, b, _)| (r, g, b)) == Some((255, 0, 255)))
        .count();
    assert!(
        magenta > 5000,
        "{magenta} magenta pixels: the background is keyed"
    );

    let face = [0xc0, 0xc0, 0xc0];
    let recoloured = pack
        .bitmap_recoloured(&Name::Id(id), &[(entry, face)])
        .expect("the toolbar reads");
    let left = (0..recoloured.height)
        .flat_map(|y| (0..recoloured.width).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            recoloured.pixel(x, y).map(|(r, g, b, _)| (r, g, b)) == Some((255, 0, 255))
        })
        .count();
    assert_eq!(left, 0, "no magenta survives the button face");
    assert_eq!(
        recoloured.pixel(0, 0).map(|(r, g, b, _)| [r, g, b]),
        Some(face),
        "the corner is the face"
    );
}

/// The seven icons the VCR animates with read by the names `FCreateStuff`
/// loads them under: 32 pixels square, the corner clear where the AND
/// mask shows the screen through, and coloured in the middle.
#[test]
fn the_vcr_icons_read_with_their_masks() {
    let Some(pack) = pack() else { return };
    for name in art::VCR_ICONS {
        let icon = pack.icon(name).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!((icon.width, icon.height), (32, 32), "{name}");
        assert_eq!(
            icon.pixel(0, 0).map(|p| p.3),
            Some(0),
            "{name}: the corner is clear"
        );
        let (r, _, _, a) = icon.pixel(16, 16).expect("the middle");
        assert_eq!(a, 255, "{name}: the middle is drawn");
        assert!(r > 128, "{name}: the burst is red");
    }
    assert!(pack.icon("NOSUCHICO").is_err());
}

/// The component pictures are thirty-two to a sheet, eight across.
#[test]
fn the_component_pictures_are_thirty_two_to_a_sheet() {
    let Some(pack) = pack() else { return };

    assert_eq!(
        art::component(0).map(|c| (c.resource, c.x, c.y)),
        Some((500, 0, 0))
    );
    assert_eq!(
        art::component(7).map(|c| (c.resource, c.x, c.y)),
        Some((500, 448, 0))
    );
    assert_eq!(
        art::component(8).map(|c| (c.resource, c.x, c.y)),
        Some((500, 0, 64))
    );
    assert_eq!(art::component(32).map(|c| c.resource), Some(501));
    assert_eq!(
        art::component(7 * 32).map(|c| c.resource),
        None,
        "past the last sheet"
    );

    // Every cell of the six full-width sheets is really there.
    for sheet in 0..6u16 {
        let picture = bitmap(&pack, Name::Id(art::COMPONENT_SHEETS[sheet as usize]));
        assert_eq!((picture.width, picture.height), (512, 256));
        for slot in 0..32u16 {
            let cell = art::component(sheet * 32 + slot).expect("a cell");
            assert!(
                picture.crop(cell.x, cell.y, 64, 64).is_some(),
                "sheet {sheet} slot {slot}"
            );
        }
    }

    // The last sheet is half as wide, so its right-hand columns are cells that
    // do not exist. Cropping is what catches that.
    let last = bitmap(&pack, Name::Id(506));
    assert_eq!((last.width, last.height), (256, 256));
    let inside = art::component(6 * 32 + 3).expect("a cell");
    assert!(last.crop(inside.x, inside.y, 64, 64).is_some());
    let outside = art::component(6 * 32 + 7).expect("a cell");
    assert!(last.crop(outside.x, outside.y, 64, 64).is_none());
}

/// The ships run down the columns and the planets run up the sheet — the two
/// sheets disagree, and both are transcribed as they are.
#[test]
fn ships_and_planets_are_indexed_differently() {
    let Some(pack) = pack() else { return };

    // Ships: four to a column, so 0..4 is the first column.
    let first = art::ship(0, ShipSize::Large);
    let second = art::ship(1, ShipSize::Large);
    assert_eq!((first.x, first.y), (0, 0));
    assert_eq!((second.x, second.y), (0, 64), "down, not across");
    assert_eq!(art::ship(4, ShipSize::Large).x, 64);
    assert_eq!(art::ship(32, ShipSize::Large).resource, 553);
    // And the small sheet is the same index at half the size.
    let small = art::ship(1, ShipSize::Small);
    assert_eq!((small.resource, small.x, small.y), (557, 0, 32));

    // There are 148 pictures and the index wraps, exactly as
    // `DrawFleetBitmap` wraps it, so nothing can land off the end of the
    // narrow fifth sheet — its five columns are the last twenty pictures.
    assert_eq!(art::SHIP_PICTURES, 148);
    let last = art::ship(147, ShipSize::Large);
    assert_eq!((last.resource, last.x, last.y), (556, 256, 192));
    assert_eq!(art::ship(148, ShipSize::Large), first, "and round again");
    let narrow = bitmap(&pack, Name::Id(556));
    assert_eq!(
        (narrow.width, narrow.height),
        (320, 256),
        "five columns wide"
    );
    for index in 0..art::SHIP_PICTURES {
        for (size, side) in [(ShipSize::Large, 64), (ShipSize::Small, 32)] {
            let cell = art::ship(index, size);
            let picture = bitmap(&pack, cell.name());
            assert!(
                picture.crop(cell.x, cell.y, side, side).is_some(),
                "ship {index} on sheet {}",
                cell.resource
            );
        }
    }

    // Planets: seven across, and the rows run up the decoded picture.
    let sheet = bitmap(&pack, Name::Id(art::PLANET_SHEET));
    assert_eq!((sheet.width, sheet.height), (448, 256));
    assert_eq!(art::planet(0).map(|c| (c.x, c.y)), Some((0, 192)));
    assert_eq!(art::planet(6).map(|c| (c.x, c.y)), Some((384, 192)));
    assert_eq!(art::planet(7).map(|c| (c.x, c.y)), Some((0, 128)));
    assert_eq!(art::planet(27).map(|c| (c.x, c.y)), Some((384, 0)));
    assert_eq!(art::planet(28), None, "twenty-eight of them");
    for index in 0..28 {
        let cell = art::planet(index).expect("a cell");
        assert!(
            sheet.crop(cell.x, cell.y, 64, 64).is_some(),
            "planet {index}"
        );
    }
}

/// A file that is not an executable is refused rather than misread.
#[test]
fn rubbish_is_refused() {
    assert!(resources(b"").is_err());
    assert!(resources(&[0u8; 4096]).is_err());
    let mut almost = vec![0u8; 4096];
    almost[0..2].copy_from_slice(b"MZ");
    assert!(resources(&almost).is_err(), "a DOS stub with no NE header");
    assert!(read_dib(&[]).is_err());
    assert!(read_dib(&[0u8; 40]).is_err(), "a header claiming nothing");
}
