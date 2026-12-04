// The macOS share menu (AirDrop, Messages, Mail…) for files, shown by the
// button that asked for it. Called from Rust on the main thread (share.rs).

#import <AppKit/AppKit.h>

// The picker must outlive the call: AppKit only holds it weakly while its
// menu is open.
static NSSharingServicePicker *current;

void pl_share(void *webview, const char *const *paths, long count, double x, double y,
              double width, double height) {
  NSView *view = (__bridge NSView *)webview;
  NSMutableArray<NSURL *> *items = [NSMutableArray arrayWithCapacity:(NSUInteger)count];
  for (long i = 0; i < count; i++) {
    NSString *path = [NSString stringWithUTF8String:paths[i]];
    if (path) [items addObject:[NSURL fileURLWithPath:path]];
  }
  if (items.count == 0 || view == nil) return;
  NSRect rect = NSMakeRect(x, y, MAX(width, 1), MAX(height, 1));
  if (!view.isFlipped) rect.origin.y = view.bounds.size.height - y - rect.size.height;
  current = [[NSSharingServicePicker alloc] initWithItems:items];
  [current showRelativeToRect:rect ofView:view preferredEdge:NSRectEdgeMinY];
}
