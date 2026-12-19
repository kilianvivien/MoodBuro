#import <AppKit/AppKit.h>
#import <CoreSpotlight/CoreSpotlight.h>
#import <UniformTypeIdentifiers/UniformTypeIdentifiers.h>
#import <objc/runtime.h>

// Tao already handles browsing activities. Forward everything except our own
// Spotlight continuations, retaining its original implementations.
typedef BOOL (*Will)(id, SEL, NSApplication *, NSString *);
typedef BOOL (*Continue)(id, SEL, NSApplication *, NSUserActivity *, id);
static Will originalWill;
static Continue originalContinue;
static void (*activate)(const char *);
static BOOL will(id self, SEL cmd, NSApplication *app, NSString *type) {
    return [type isEqualToString:CSSearchableItemActionType] || originalWill(self, cmd, app, type);
}
static BOOL resumeActivity(id self, SEL cmd, NSApplication *app, NSUserActivity *activity, id handler) {
    if (![activity.activityType isEqualToString:CSSearchableItemActionType])
        return originalContinue(self, cmd, app, activity, handler);
    NSString *key = activity.userInfo[CSSearchableItemActivityIdentifier];
    if (![key isKindOfClass:NSString.class] || key.length != 64 || !key.UTF8String) return NO;
    activate(key.UTF8String);
    return YES;
}
void mb_spotlight_install(void (*callback)(const char *)) {
    if (!NSBundle.mainBundle.bundleIdentifier.length) return;
    Class cls = [NSApp.delegate class];
    Method first = class_getInstanceMethod(cls, @selector(application:willContinueUserActivityWithType:));
    Method second = class_getInstanceMethod(cls, @selector(application:continueUserActivity:restorationHandler:));
    if (!first || !second || originalWill) return;
    activate = callback;
    originalWill = (Will)method_setImplementation(first, (IMP)will);
    originalContinue = (Continue)method_setImplementation(second, (IMP)resumeActivity);
}

// Coalesce concurrent refreshes. Finish deletion before inserting a replacement
// snapshot, including when the last account disappears.
static NSDictionary *pending;
static NSDictionary *indexed;
static BOOL busy;
static void pump(void) {
    if (busy || !pending) return;
    NSDictionary *snapshot = pending;
    pending = nil;
    if ([snapshot isEqual:indexed]) return;
    busy = YES;
    CSSearchableIndex *index = CSSearchableIndex.defaultSearchableIndex;
    NSString *domain = @"app.moodburo.metadata";
    void (^finish)(NSError *) = ^(NSError *error) {
        dispatch_async(dispatch_get_main_queue(), ^{
            indexed = error ? nil : snapshot;
            busy = NO;
            pump();
        });
    };
    [index deleteSearchableItemsWithDomainIdentifiers:@[domain] completionHandler:^(NSError *error) {
        if (error || !snapshot.count) { finish(error); return; }
        NSMutableArray *items = [NSMutableArray array];
        for (NSString *key in snapshot) {
            CSSearchableItemAttributeSet *attrs = [[CSSearchableItemAttributeSet alloc] initWithContentType:UTTypeItem];
            attrs.title = snapshot[key];
            CSSearchableItem *item = [[CSSearchableItem alloc] initWithUniqueIdentifier:key domainIdentifier:domain attributeSet:attrs];
            item.expirationDate = NSDate.distantFuture;
            [items addObject:item];
        }
        [index indexSearchableItems:items completionHandler:finish];
    }];
}
void mb_spotlight_update(const void *bytes, size_t length) {
    @autoreleasepool {
        if (!activate) return;
        NSData *data = [NSData dataWithBytes:bytes length:length];
        NSDictionary *snapshot = [NSJSONSerialization JSONObjectWithData:data options:0 error:nil];
        if (snapshot) dispatch_async(dispatch_get_main_queue(), ^{ pending = snapshot; pump(); });
    }
}
