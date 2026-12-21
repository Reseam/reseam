// SPDX-FileCopyrightText: 2026 Reseam contributors <https://reseam.app>
// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::common::{self, TestResult};
use reseam_dex::{
    AccessFlags, AnnotationItem, AnnotationVisibility, AnnotationsDirectory, CodeItem, DexFile,
    DexHeader, DexVersion, EncodedField, EncodedMethod, Instruction, Metadata, ParseOptions, parse,
};
use std::sync::Arc;

#[test]
fn unremapped_write_sorts_unsorted_class_members() -> TestResult {
    let mut dex = DexFile::new(DexHeader::new(DexVersion::V039));
    dex.create_class(
        "Lexample/Sort;",
        AccessFlags::PUBLIC,
        Some("Ljava/lang/Object;"),
    )?;
    dex.intern_field("Lexample/Sort;", "aField", "I")?;
    dex.intern_field("Lexample/Sort;", "bField", "I")?;
    dex.intern_method("Lexample/Sort;", "aMethod", "()V")?;
    dex.intern_method("Lexample/Sort;", "bMethod", "()V")?;
    dex.intern_type("Lexample/Tag;")?;
    let mut clean = parse(&common::write(&dex)?, ParseOptions::default())?;
    let host_ty = clean
        .find_type_idx("Lexample/Sort;")
        .ok_or("missing class")?;
    let fa = clean
        .find_field(host_ty, "aField", "I")
        .ok_or("missing fa")?;
    let fb = clean
        .find_field(host_ty, "bField", "I")
        .ok_or("missing fb")?;
    let ma = clean
        .find_method(host_ty, "aMethod", "()V")
        .ok_or("missing ma")?;
    let mb = clean
        .find_method(host_ty, "bMethod", "()V")
        .ok_or("missing mb")?;
    let ann_ty = clean.find_type_idx("Lexample/Tag;").ok_or("missing tag")?;
    let empty_code = Arc::new(CodeItem::new(1, 0, 0, vec![Instruction::ReturnVoid])?);

    let class = clean.class_mut(0)?;
    for field in [fb, fa] {
        class.add_static_field(EncodedField {
            field,
            access_flags: AccessFlags::PUBLIC | AccessFlags::STATIC,
        });
    }
    for method in [mb, ma] {
        class.add_method(EncodedMethod {
            method,
            access_flags: AccessFlags::PUBLIC | AccessFlags::STATIC,
            code: Some(empty_code.clone()),
        });
    }
    let ann_item = vec![AnnotationItem {
        visibility: AnnotationVisibility::Runtime,
        type_: ann_ty,
        elements: Vec::new(),
    }];
    class.annotations = Some(Box::new(Metadata::new(AnnotationsDirectory {
        fields: vec![(fb, ann_item.clone()), (fa, ann_item.clone())],
        methods: vec![(mb, ann_item.clone()), (ma, ann_item)],
        ..AnnotationsDirectory::default()
    })));

    let rewritten = common::write(&clean)?;
    let reparsed = parse(&rewritten, ParseOptions::default())?;
    let def = reparsed.classes().read(0, ParseOptions::default())?;
    let data = def.class_data.as_ref().ok_or("missing class data")?;
    assert!(
        data.static_fields
            .windows(2)
            .all(|w| w[0].field < w[1].field)
    );
    assert!(
        data.direct_methods
            .windows(2)
            .all(|w| w[0].method < w[1].method)
    );
    let anns = def
        .annotations
        .as_ref()
        .ok_or("missing annotations")?
        .read()?;
    assert!(anns.fields.windows(2).all(|w| w[0].0 < w[1].0));
    assert!(anns.methods.windows(2).all(|w| w[0].0 < w[1].0));
    Ok(())
}
