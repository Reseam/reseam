// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

use super::*;

#[test]
fn a_class_is_found_by_the_type_its_holder_gave_it() {
    let mut dex = DexFile::new(DexHeader::new(crate::DexVersion::V035));
    for name in ["LA;", "LB;", "LC;"] {
        dex.create_class(name, AccessFlags::PUBLIC, Some("Ljava/lang/Object;"))
            .unwrap();
    }
    let [a, b, renamed] = ["LA;", "LB;", "LRenamed;"].map(|name| dex.intern_type(name).unwrap());
    assert_eq!(dex.classes().index_of_type(a), Some(0));

    dex.class_mut(0).unwrap().class_type = renamed;
    assert_eq!(dex.classes().index_of_type(renamed), Some(0));
    assert_eq!(dex.classes().index_of_type(a), None);

    // Granting the class again, then another one, keeps both answers.
    dex.class_mut(0).unwrap().access_flags |= AccessFlags::FINAL;
    dex.class_mut(1).unwrap().access_flags |= AccessFlags::FINAL;
    assert_eq!(dex.classes().index_of_type(renamed), Some(0));
    assert_eq!(dex.classes().index_of_type(a), None);
    assert_eq!(dex.classes().index_of_type(b), Some(1));

    dex.class_mut(0).unwrap().class_type = a;
    dex.class_mut(2).unwrap().access_flags |= AccessFlags::FINAL;
    assert_eq!(dex.classes().index_of_type(a), Some(0));
    assert_eq!(dex.classes().index_of_type(renamed), None);
}
