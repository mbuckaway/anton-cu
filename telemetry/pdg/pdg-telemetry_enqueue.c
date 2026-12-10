
//WARNING: Variable defined which should be unmapped: var_bp_58h
//WARNING: Variable defined which should be unmapped: var_60h

void sym.Telemetry.Sender.enqueue_...yAA0A5EventOF_(int64_t arg1)

{
    int64_t iVar1;
    int64_t iVar2;
    int64_t iVar3;
    ulong uVar4;
    ulong uVar5;
    ulong uVar6;
    ulong uVar7;
    int64_t extraout_x8;
    int64_t extraout_x8_00;
    int64_t unaff_x20;
    int64_t iVar8;
    int64_t iVar9;
    int64_t iVar10;
    int64_t iVar11;
    ulong uStack_a0;
    ulong uStack_98;
    int64_t var_90h;
    int64_t var_88h;
    int64_t var_80h;
    int64_t var_78h;
    int64_t var_70h;
    int64_t var_68h;
    int64_t var_60h;
    int64_t var_bp_58h;
    
    //Telemetry.Sender.enqueue(...yAA0A5EventOF)
    iVar1 = sym.imp.Dispatch.WorkItemFlags...VMa(0);
    uVar5 = _reloc.Dispatch.WorkItemFlags...VMa;
    iVar11 = *(iVar1 + -8);
    (*_reloc.__chkstk_darwin)(*(iVar11 + 0x40));
    iVar8 = &uStack_a0 - (extraout_x8 + 0xfU & 0xfffffffffffffff0);
    iVar2 = sym.imp.Dispatch.QoS...VMa(0);
    iVar10 = *(iVar2 + -8);
    (*_reloc.__chkstk_darwin)(*(iVar10 + 0x40));
    iVar9 = iVar8 - (extraout_x8_00 + 0xfU & 0xfffffffffffffff0);
    uStack_a0 = *(unaff_x20 + _obj.Telemetry.Sender.queue._6B15D47FD8C0CD59F70BCBD629797533...variable_...pWvd_);
    iVar3 = sym.imp.swift_allocObject(0x100635230,0x70,7);
    *(iVar3 + 0x10) = unaff_x20;
    sym.Telemetry.Event._...Ob_(arg1,iVar3 + 0x18);
    var_70h = sym.Telemetry.Sender.enqueue_...A_;
    var_90h = _reloc._NSConcreteStackBlock;
    var_88h = *0x10055af58;
    var_80h = sym....sIegh_IeyBh_TR;
    var_78h = obj._block_descriptor.6_6;
    var_68h = iVar3;
    uVar4 = sym.imp._Block_copy(&var_90h);
    sym.imp.swift_retain();
    sym.Telemetry.Event._...Or_(arg1);
    sym.imp.Dispatch.QoS.unspecified_...vgZ_(iVar9);
    uStack_98 = _reloc._swiftEmptyArrayStorage;
    uVar5 = sym....sSo18NSFileAttributeKeyaABSHSCWlTm
                      (obj.Dispatch.WorkItemFlags...VACs10SetAlgebraAAWL,uVar5,
                       _reloc.Dispatch.WorkItemFlags...Vs10SetAlgebraAAMc);
    uVar6 = sym.___swift_instantiateConcreteTypeFromMangledName(obj....sSay8Dispatch0A13WorkItemFlagsVGMD);
    uVar7 = sym....sSaySo17OS_dispatch_queueC8DispatchE10AttributesVGSayxGSTsWlTm_7
                      (obj....sSay8Dispatch0A13WorkItemFlagsVGSayxGSTsWL,obj....sSay8Dispatch0A13WorkItemFlagsVGMD);
    sym.imp.SetAlgebra...ncSTRd__7ElementQyd__ACRtzlufCTj(iVar8,&uStack_98,uVar6,uVar7,iVar1,uVar5);
    sym.imp.OS_dispatch_queue.Dispatch.allocatorbool___:_GenericAccessor___._...D3QoSVAC0D13WorkItemFlagsVyyXBtF_
              (0,iVar9,iVar8,uVar4);
    sym.imp._Block_release(uVar4);
    (**(iVar11 + 8))(iVar8,iVar1);
    (**(iVar10 + 8))(iVar9,iVar2);
    sym.imp.swift_release(var_68h);
    return;
}

