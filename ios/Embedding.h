#import <UIKit/UIKit.h>
#include <stdbool.h>

void guess_game_ios_register_app(void);
void guess_game_ios_set_preferences(bool dark, bool reduce_motion);
char *guess_game_ios_startup_error(void);
void guess_game_ios_free_string(char *ptr);
void gpui_ios_set_embedded(void);
void gpui_ios_run_demo(void);
void *gpui_ios_get_window(void);
void *gpui_ios_view_controller(void *window);
void gpui_ios_layout_view(void *window);
bool gpui_ios_request_frame(void *window);
void gpui_ios_set_frame_waker(void *window, void (*waker)(void *), void *context);
void gpui_ios_did_become_active(void *app);
void gpui_ios_will_resign_active(void *app);
