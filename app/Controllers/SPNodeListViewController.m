#import "SPNodeListViewController.h"
#import "../Models/SPNode.h"
#import "../Models/SPNodeStore.h"
#import "../Services/SPDaemonClient.h"
#import "../Theme/SPTheme.h"
#import "SPNodeEditViewController.h"
#import "SPQRScanViewController.h"

@interface SPNodeListViewController () <SPQRScanDelegate>
@end

@implementation SPNodeListViewController

- (void)viewDidLoad {
    [super viewDidLoad];
    self.title = @"节点";
    self.tableView.backgroundView = nil;
    self.tableView.backgroundColor = [SPTheme pinstripeBackgroundColor];

    self.navigationItem.rightBarButtonItem = [[UIBarButtonItem alloc]
        initWithBarButtonSystemItem:UIBarButtonSystemItemAdd
                             target:self
                             action:@selector(showAddSheet)];
}

- (void)viewWillAppear:(BOOL)animated {
    [super viewWillAppear:animated];
    [self.tableView reloadData];
}

- (void)showAddSheet {
    UIActionSheet *sheet = [[UIActionSheet alloc] initWithTitle:@"添加节点"
                                                       delegate:self
                                              cancelButtonTitle:@"取消"
                                         destructiveButtonTitle:nil
                                              otherButtonTitles:@"扫描二维码", @"从剪贴板导入", @"手动添加", nil];
    [sheet showFromTabBar:self.tabBarController.tabBar];
}

- (void)actionSheet:(UIActionSheet *)actionSheet clickedButtonAtIndex:(NSInteger)buttonIndex {
    if (buttonIndex == 0) {
        SPQRScanViewController *scanner = [[SPQRScanViewController alloc] init];
        scanner.delegate = self;
        UINavigationController *nav = [[UINavigationController alloc] initWithRootViewController:scanner];
        [self presentViewController:nav animated:YES completion:nil];
    } else if (buttonIndex == 1) {
        NSString *clip = [UIPasteboard generalPasteboard].string;
        if (!clip.length) {
            UIAlertView *a = [[UIAlertView alloc] initWithTitle:@"剪贴板为空"
                                                        message:@"请先复制 vless://、ss:// 或 ssr:// 节点链接。"
                                                       delegate:nil
                                              cancelButtonTitle:@"好"
                                              otherButtonTitles:nil];
            [a show];
            return;
        }
        [self importNodeURI:clip];
    } else if (buttonIndex == 2) {
        SPNodeEditViewController *editor = [[SPNodeEditViewController alloc] initWithStyle:UITableViewStyleGrouped];
        [self.navigationController pushViewController:editor animated:YES];
    }
}

- (void)qrScannerDidDecodeURI:(NSString *)uri {
    [self importNodeURI:uri];
}

- (void)importNodeURI:(NSString *)uri {
    [[SPDaemonClient sharedClient] parseURI:uri completion:^(SPNode *node, NSString *err) {
        if (node) {
            [[SPNodeStore sharedStore] addOrUpdateNode:node];
            [self.tableView reloadData];
            UIAlertView *ok = [[UIAlertView alloc] initWithTitle:@"导入成功"
                                                         message:[NSString stringWithFormat:@"[%@] %@", [node protocolBadgeTitle], node.name]
                                                        delegate:nil
                                               cancelButtonTitle:@"好"
                                               otherButtonTitles:nil];
            [ok show];
        } else {
            UIAlertView *fail = [[UIAlertView alloc] initWithTitle:@"导入失败"
                                                           message:(err ?: @"无效节点链接")
                                                          delegate:nil
                                                 cancelButtonTitle:@"好"
                                                 otherButtonTitles:nil];
            [fail show];
        }
    }];
}

#pragma mark - UITableViewDataSource

- (NSInteger)numberOfSectionsInTableView:(UITableView *)tableView {
    return 1;
}

- (NSInteger)tableView:(UITableView *)tableView numberOfRowsInSection:(NSInteger)section {
    return [SPNodeStore sharedStore].nodes.count;
}

- (NSString *)tableView:(UITableView *)tableView titleForFooterInSection:(NSInteger)section {
    return [SPNodeStore sharedStore].nodes.count == 0
        ? @"点击右上角 + 可扫码导入 VLESS / Reality / SS / SSR 节点。"
        : @"点击节点切换为当前激活；左滑可删除。";
}

- (UITableViewCell *)tableView:(UITableView *)tableView cellForRowAtIndexPath:(NSIndexPath *)indexPath {
    static NSString *cellId = @"SPNodeCell";
    UITableViewCell *cell = [tableView dequeueReusableCellWithIdentifier:cellId];
    if (!cell) {
        cell = [[UITableViewCell alloc] initWithStyle:UITableViewCellStyleSubtitle reuseIdentifier:cellId];
        cell.textLabel.font = [SPTheme titleFontOfSize:15.0f];
        cell.textLabel.textColor = [SPTheme primaryTextColor];
        cell.detailTextLabel.font = [SPTheme bodyFontOfSize:12.0f];
        cell.detailTextLabel.textColor = [SPTheme secondaryTextColor];
    }

    SPNode *node = [SPNodeStore sharedStore].nodes[indexPath.row];
    cell.textLabel.text = [NSString stringWithFormat:@"[%@] %@", [node protocolBadgeTitle], node.name];
    NSString *rtt = (node.latencyMs >= 0) ? [NSString stringWithFormat:@" · %ld ms", (long)node.latencyMs] : @"";
    cell.detailTextLabel.text = [NSString stringWithFormat:@"%@%@", [node summaryLine], rtt];

    NSString *activeId = [SPNodeStore sharedStore].activeNodeId;
    cell.accessoryType = [node.nodeId isEqualToString:activeId]
        ? UITableViewCellAccessoryCheckmark
        : UITableViewCellAccessoryNone;
    return cell;
}

- (void)tableView:(UITableView *)tableView didSelectRowAtIndexPath:(NSIndexPath *)indexPath {
    [tableView deselectRowAtIndexPath:indexPath animated:YES];
    SPNode *node = [SPNodeStore sharedStore].nodes[indexPath.row];
    [SPNodeStore sharedStore].activeNodeId = node.nodeId;
    [[SPNodeStore sharedStore] save];
    [tableView reloadData];
}

- (void)tableView:(UITableView *)tableView
commitEditingStyle:(UITableViewCellEditingStyle)editingStyle
forRowAtIndexPath:(NSIndexPath *)indexPath {
    if (editingStyle == UITableViewCellEditingStyleDelete) {
        [[SPNodeStore sharedStore] removeNodeAtIndex:(NSUInteger)indexPath.row];
        [tableView deleteRowsAtIndexPaths:@[indexPath] withRowAnimation:UITableViewRowAnimationFade];
    }
}

@end
