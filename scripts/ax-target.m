// SPDX-License-Identifier: LicenseRef-Proprietary
//
// ax-target.m — synthetic AppKit target for the RT157 real-AX conformance
// harness. It creates one standard window with a label, an editable text
// field and a button after the application finishes launching, then writes a
// ready line with its pid to the log path in ANTON_CU_AX_TARGET_LOG. It never
// requests a TCC permission and never reads or writes user data.

#import <Cocoa/Cocoa.h>
#include <stdio.h>
#include <unistd.h>

static NSFileHandle *gLogHandle = nil;

static void writeLine(NSString *line) {
    if (gLogHandle == nil) {
        return;
    }
    NSString *text = [line stringByAppendingString:@"\n"];
    [gLogHandle writeData:[text dataUsingEncoding:NSUTF8StringEncoding]];
    [gLogHandle synchronizeFile];
}

@interface TargetDelegate : NSObject <NSApplicationDelegate>
@property(nonatomic, strong) NSWindow *window;
@property(nonatomic, strong) NSTextField *field;
@property(nonatomic, strong) NSButton *button;
@end

@implementation TargetDelegate

- (void)applicationDidFinishLaunching:(NSNotification *)notification {
    NSApplication *app = [NSApplication sharedApplication];
    NSWindow *window = [[NSWindow alloc]
        initWithContentRect:NSMakeRect(280, 240, 480, 320)
                  styleMask:(NSWindowStyleMaskTitled | NSWindowStyleMaskClosable)
                    backing:NSBackingStoreBuffered
                      defer:NO];
    window.title = @"Anton-CU AX Target";
    NSTextField *label = [[NSTextField alloc] initWithFrame:NSMakeRect(20, 260, 440, 24)];
    label.stringValue = @"Anton-CU AX target label";
    label.editable = NO;
    label.bordered = NO;
    label.drawsBackground = NO;
    [[window contentView] addSubview:label];
    NSTextField *field = [[NSTextField alloc] initWithFrame:NSMakeRect(20, 180, 440, 24)];
    field.placeholderString = @"Anton-CU AX target field";
    [[window contentView] addSubview:field];
    NSButton *button = [[NSButton alloc] initWithFrame:NSMakeRect(20, 120, 120, 32)];
    button.title = @"Act";
    button.bezelStyle = NSBezelStyleRounded;
    [[window contentView] addSubview:button];
    [window makeKeyAndOrderFront:nil];
    self.window = window;
    self.field = field;
    self.button = button;
    [app activateIgnoringOtherApps:YES];
    writeLine([NSString stringWithFormat:@"target-ready pid=%d", (int)getpid()]);
}

@end

int main(int argc, const char *argv[]) {
    @autoreleasepool {
        NSString *logPath = [NSTemporaryDirectory() stringByAppendingPathComponent:@"ax-target.log"];
        NSString *envLog = [NSProcessInfo processInfo].environment[@"ANTON_CU_AX_TARGET_LOG"];
        if (envLog.length > 0) {
            logPath = envLog;
        }
        for (int i = 1; i < argc; i++) {
            NSString *arg = [NSString stringWithUTF8String:argv[i]];
            if ([arg isEqualToString:@"--log"] && i + 1 < argc) {
                i += 1;
                logPath = [NSString stringWithUTF8String:argv[i]];
            }
        }
        if (![[NSFileManager defaultManager] fileExistsAtPath:logPath]) {
            [[NSFileManager defaultManager] createFileAtPath:logPath contents:nil attributes:nil];
        }
        gLogHandle = [NSFileHandle fileHandleForWritingAtPath:logPath];
        if (gLogHandle == nil) {
            fprintf(stderr, "ax-target: cannot open log\n");
            return 2;
        }
        NSApplication *app = [NSApplication sharedApplication];
        [app setActivationPolicy:NSApplicationActivationPolicyRegular];
        TargetDelegate *delegate = [TargetDelegate new];
        [app setDelegate:delegate];
        static TargetDelegate *strongDelegate = nil;
        strongDelegate = delegate;
        (void)strongDelegate;
        [app run];
    }
    return 0;
}
