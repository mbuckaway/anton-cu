// SPDX-License-Identifier: LicenseRef-Proprietary
//
// input-observer.m — synthetic AppKit observer for the RE4 input conformance
// harness. It creates one standard window with an editable text field after
// the application finishes launching, writes a ready line with its pid and
// window geometry, and appends every local NSEvent it receives as one JSON
// line. It never requests a TCC permission and never reads or writes user
// data.

#import <Cocoa/Cocoa.h>
#include <stdio.h>
#include <stdlib.h>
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

static NSString *escapeJSON(NSString *value) {
    if (value == nil) {
        return @"";
    }
    NSMutableString *out = [NSMutableString stringWithString:value];
    [out replaceOccurrencesOfString:@"\\" withString:@"\\\\" options:0 range:NSMakeRange(0, out.length)];
    [out replaceOccurrencesOfString:@"\"" withString:@"\\\"" options:0 range:NSMakeRange(0, out.length)];
    [out replaceOccurrencesOfString:@"\n" withString:@"\\n" options:0 range:NSMakeRange(0, out.length)];
    [out replaceOccurrencesOfString:@"\r" withString:@"\\r" options:0 range:NSMakeRange(0, out.length)];
    [out replaceOccurrencesOfString:@"\t" withString:@"\\t" options:0 range:NSMakeRange(0, out.length)];
    return out;
}

@interface ObserverDelegate : NSObject <NSApplicationDelegate>
@property(nonatomic, strong) NSWindow *window;
@property(nonatomic, strong) NSTextField *field;
@property(nonatomic, strong) id monitor;
@property(nonatomic) BOOL selftest;
@end

@implementation ObserverDelegate

- (NSString *)fieldsForEvent:(NSEvent *)event {
    NSEventType type = event.type;
    NSNumber *raw = @((long)type);
    double timestamp = [NSProcessInfo processInfo].systemUptime;
    NSMutableString *json = [NSMutableString stringWithFormat:
        @"{\"event\":\"nsevent\",\"type\":%@,\"ts\":%.6f", raw, timestamp];
    if (type == NSEventTypeKeyDown || type == NSEventTypeKeyUp) {
        NSString *chars = escapeJSON(event.characters ?: @"");
        [json appendFormat:@",\"key_code\":%lu,\"chars\":\"%@\"",
            (unsigned long)event.keyCode, chars];
    } else if (type == NSEventTypeMouseMoved ||
               type == NSEventTypeLeftMouseDragged ||
               type == NSEventTypeRightMouseDragged ||
               type == NSEventTypeOtherMouseDragged ||
               type == NSEventTypeOtherMouseDown ||
               type == NSEventTypeOtherMouseUp) {
        NSPoint location = event.locationInWindow;
        NSPoint screenPoint = [self.window convertPointToScreen:location];
        [json appendFormat:@",\"button\":%ld,\"location_x\":%.3f,\"location_y\":%.3f,"
            @"\"screen_x\":%.3f,\"screen_y\":%.3f",
            (long)event.buttonNumber, location.x, location.y, screenPoint.x, screenPoint.y];
    } else if (type == NSEventTypeLeftMouseDown || type == NSEventTypeLeftMouseUp ||
               type == NSEventTypeRightMouseDown || type == NSEventTypeRightMouseUp) {
        NSPoint location = event.locationInWindow;
        NSPoint screenPoint = [self.window convertPointToScreen:location];
        [json appendFormat:@",\"button\":%ld,\"click_count\":%ld,"
            @"\"location_x\":%.3f,\"location_y\":%.3f,"
            @"\"screen_x\":%.3f,\"screen_y\":%.3f",
            (long)event.buttonNumber, (long)event.clickCount,
            location.x, location.y, screenPoint.x, screenPoint.y];
    } else if (type == NSEventTypeScrollWheel) {
        NSPoint location = event.locationInWindow;
        NSPoint screenPoint = [self.window convertPointToScreen:location];
        [json appendFormat:@",\"scroll_x\":%.3f,\"scroll_y\":%.3f,"
            @"\"location_x\":%.3f,\"location_y\":%.3f,"
            @"\"screen_x\":%.3f,\"screen_y\":%.3f",
            event.scrollingDeltaX, event.scrollingDeltaY,
            location.x, location.y, screenPoint.x, screenPoint.y];
    }
    [json appendString:@"}"];
    return json;
}

- (void)applicationDidFinishLaunching:(NSNotification *)notification {
    NSApplication *app = [NSApplication sharedApplication];
    NSWindow *window = [[NSWindow alloc]
        initWithContentRect:NSMakeRect(240, 240, 480, 320)
                  styleMask:(NSWindowStyleMaskTitled | NSWindowStyleMaskClosable)
                    backing:NSBackingStoreBuffered
                      defer:NO];
    window.title = @"Anton-CU Observer";
    NSTextField *field = [[NSTextField alloc] initWithFrame:NSMakeRect(20, 180, 440, 24)];
    field.placeholderString = @"Anton-CU observer text field";
    [[window contentView] addSubview:field];
    [window makeKeyAndOrderFront:nil];
    [window makeFirstResponder:field];
    self.window = window;
    self.field = field;
    [app activateIgnoringOtherApps:YES];

    NSEventMask mask = NSEventMaskKeyDown | NSEventMaskKeyUp |
        NSEventMaskLeftMouseDown | NSEventMaskLeftMouseUp |
        NSEventMaskRightMouseDown | NSEventMaskRightMouseUp |
        NSEventMaskOtherMouseDown | NSEventMaskOtherMouseUp |
        NSEventMaskMouseMoved | NSEventMaskLeftMouseDragged |
        NSEventMaskRightMouseDragged | NSEventMaskOtherMouseDragged |
        NSEventMaskScrollWheel;
    __weak ObserverDelegate *weakSelf = self;
    self.monitor = [NSEvent addLocalMonitorForEventsMatchingMask:mask
        handler:^NSEvent *(NSEvent *event) {
            ObserverDelegate *strongSelf = weakSelf;
            if (strongSelf != nil) {
                writeLine([strongSelf fieldsForEvent:event]);
            }
            return event;
        }];

    NSRect frame = window.frame;
    CGFloat screenHeight = NSScreen.screens.firstObject.frame.size.height;
    CGFloat cgY = screenHeight - (frame.origin.y + frame.size.height);
    writeLine([NSString stringWithFormat:
        @"observer-ready pid=%d window=%ld cg_x=%d cg_y=%d width=%d height=%d",
        (int)getpid(), (long)window.windowNumber,
        (int)frame.origin.x, (int)cgY,
        (int)frame.size.width, (int)frame.size.height]);

    dispatch_after(dispatch_time(DISPATCH_TIME_NOW, (int64_t)(1.0 * NSEC_PER_SEC)),
                   dispatch_get_main_queue(), ^{
        writeLine(@"observer-alive");
    });

    if (self.selftest) {
        dispatch_after(dispatch_time(DISPATCH_TIME_NOW, (int64_t)(0.4 * NSEC_PER_SEC)),
                       dispatch_get_main_queue(), ^{
            writeLine(@"observer-selftest-fire");
            NSEvent *event = [NSEvent keyEventWithType:NSEventTypeKeyUp
                                              location:NSZeroPoint
                                         modifierFlags:0
                                             timestamp:[NSProcessInfo processInfo].systemUptime
                                          windowNumber:window.windowNumber
                                               context:nil
                                            characters:@"a"
                           charactersIgnoringModifiers:@"a"
                                             isARepeat:NO
                                               keyCode:0];
            if (event != nil) {
                writeLine(@"observer-selftest-event");
                [app sendEvent:event];
            } else {
                writeLine(@"observer-selftest-nil");
            }
        });
    }
}

@end

int main(int argc, const char *argv[]) {
    @autoreleasepool {
        NSString *logPath = [NSTemporaryDirectory() stringByAppendingPathComponent:@"input-observer.log"];
        NSString *envLog = [NSProcessInfo processInfo].environment[@"ANTON_CU_OBSERVER_LOG"];
        if (envLog.length > 0) {
            logPath = envLog;
        }
        BOOL selftest = NO;
        for (int i = 1; i < argc; i++) {
            NSString *arg = [NSString stringWithUTF8String:argv[i]];
            if ([arg isEqualToString:@"--log"] && i + 1 < argc) {
                i += 1;
                logPath = [NSString stringWithUTF8String:argv[i]];
            } else if ([arg isEqualToString:@"--selftest"]) {
                selftest = YES;
            }
        }
        if (![[NSFileManager defaultManager] fileExistsAtPath:logPath]) {
            [[NSFileManager defaultManager] createFileAtPath:logPath contents:nil attributes:nil];
        }
        gLogHandle = [NSFileHandle fileHandleForWritingAtPath:logPath];
        if (gLogHandle == nil) {
            fprintf(stderr, "input-observer: cannot open log\n");
            return 2;
        }
        NSApplication *app = [NSApplication sharedApplication];
        [app setActivationPolicy:NSApplicationActivationPolicyRegular];
        ObserverDelegate *delegate = [ObserverDelegate new];
        delegate.selftest = selftest;
        [app setDelegate:delegate];
        static ObserverDelegate *strongDelegate = nil;
        strongDelegate = delegate;
        (void)strongDelegate;
        [app run];
    }
    return 0;
}
