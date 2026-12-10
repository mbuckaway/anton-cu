
void sym.Telemetry.URLSession.Transport.send.completion.Foundation.URLRequest.Error_...SgYbctF_
               (int64_t arg1,int64_t arg2,int64_t arg3,int64_t arg4)

{
    void *instance;
    ulong uVar1;
    void *pvVar2;
    ulong uStack_70;
    ulong uStack_68;
    code *pcStack_60;
    code *pcStack_58;
    code *pcStack_50;
    void *pvStack_48;
    
    //Telemetry.URLSession.Transport.send.completion.Foundation.URLRequest.Error(...SgYbctF)
    instance = sym.imp.Foundation.URLRequest._bridgeToObjectiveC.NSURLRequest_...F_();
    pvStack_48 = sym.imp.swift_allocObject(0x1006351e0,0x20,7);
    *(pvStack_48 + 0x10) = arg2;
    *(pvStack_48 + 0x18) = arg3;
    pcStack_50 = sym.Telemetry.URLSession.Transport.send.completion.Foundation.URLRequest.Error.Data.NSURLResponse_...A_
    ;
    uStack_70 = _reloc._NSConcreteStackBlock;
    uStack_68 = *0x10055af58;
    pcStack_60 = sym.Foundation.Data:_GenericAccessor__S_...R_;
    pcStack_58 = obj._block_descriptor_50;
    uVar1 = sym.imp._Block_copy(&uStack_70);
    pvVar2 = pvStack_48;
    sym.imp.swift_retain(arg3);
    sym.imp.swift_release(pvVar2);
    pvVar2 = sym.imp.objc_msgSend(arg4,_reloc.fixup.dataTaskWithRequest:completionH,instance,uVar1);
    pvVar2 = sym.imp.objc_retainAutoreleasedReturnValue(pvVar2);
    sym.imp._Block_release(uVar1);
    sym.imp.objc_release(instance);
    sym.imp.objc_msgSend(pvVar2,_reloc.fixup.resume);
    sym.imp.objc_release(pvVar2);
    return;
}

