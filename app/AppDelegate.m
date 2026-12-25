#import "AppDelegate.h"
#import "Theme/SPTheme.h"
#import "Controllers/SPMainViewController.h"
#import "Controllers/SPNodeListViewController.h"
#import "Controllers/SPGroupsViewController.h"
#import "Controllers/SPSettingsViewController.h"

@implementation AppDelegate

- (BOOL)application:(UIApplication *)application didFinishLaunchingWithOptions:(NSDictionary *)launchOptions {
    self.window = [[UIWindow alloc] initWithFrame:[[UIScreen mainScreen] bounds]];

    [SPTheme applyGlobalAppearance];

    SPMainViewController *mainVC = [[SPMainViewController alloc] init];
    UINavigationController *mainNav = [[UINavigationController alloc] initWithRootViewController:mainVC];
    mainNav.tabBarItem = [[UITabBarItem alloc] initWithTitle:@"连接" image:[UIImage imageNamed:@"tab_connect.png"] tag:0];

    SPNodeListViewController *nodesVC = [[SPNodeListViewController alloc] initWithStyle:UITableViewStyleGrouped];
    UINavigationController *nodesNav = [[UINavigationController alloc] initWithRootViewController:nodesVC];
    nodesNav.tabBarItem = [[UITabBarItem alloc] initWithTitle:@"节点" image:[UIImage imageNamed:@"tab_nodes.png"] tag:1];

    SPGroupsViewController *groupsVC = [[SPGroupsViewController alloc] initWithStyle:UITableViewStyleGrouped];
    UINavigationController *groupsNav = [[UINavigationController alloc] initWithRootViewController:groupsVC];
    groupsNav.tabBarItem = [[UITabBarItem alloc] initWithTitle:@"分组" image:[UIImage imageNamed:@"tab_nodes.png"] tag:2];

    SPSettingsViewController *settingsVC = [[SPSettingsViewController alloc] initWithStyle:UITableViewStyleGrouped];
    UINavigationController *settingsNav = [[UINavigationController alloc] initWithRootViewController:settingsVC];
    settingsNav.tabBarItem = [[UITabBarItem alloc] initWithTitle:@"设置" image:[UIImage imageNamed:@"tab_settings.png"] tag:3];

    self.tabBarController = [[UITabBarController alloc] init];
    self.tabBarController.viewControllers = @[mainNav, nodesNav, groupsNav, settingsNav];

    self.window.rootViewController = self.tabBarController;
    [self.window makeKeyAndVisible];
    return YES;
}

@end
