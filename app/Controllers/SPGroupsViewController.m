#import "SPGroupsViewController.h"
#import "../Models/SPNode.h"
#import "../Models/SPNodeStore.h"
#import "../Services/SPDaemonClient.h"
#import "../Theme/SPTheme.h"

#pragma mark - SPGroupRulesViewController (View / Add / Edit / Delete rules in a group)

@interface SPGroupRulesViewController : UITableViewController <UIAlertViewDelegate>
@property (nonatomic, copy) NSString *groupName;
@property (nonatomic, strong) NSMutableArray *rules;
@property (nonatomic, assign) NSInteger totalRulesInGroup;
@property (nonatomic, assign) BOOL truncated;
@property (nonatomic, copy) NSString *editingRuleLine;
@end

@implementation SPGroupRulesViewController

- (void)viewDidLoad {
    [super viewDidLoad];
    self.title = self.groupName.length ? self.groupName : @"规则详情";
    self.tableView.backgroundView = nil;
    self.tableView.backgroundColor = [SPTheme pinstripeBackgroundColor];
    self.rules = [NSMutableArray array];

    UIBarButtonItem *addBtn = [[UIBarButtonItem alloc]
        initWithBarButtonSystemItem:UIBarButtonSystemItemAdd
                             target:self
                             action:@selector(addRuleTapped)];
    self.editButtonItem.title = @"编辑";
    self.navigationItem.rightBarButtonItems = @[addBtn, self.editButtonItem];
    [self reloadRules];
}

- (void)setEditing:(BOOL)editing animated:(BOOL)animated {
    [super setEditing:editing animated:animated];
    self.editButtonItem.title = editing ? @"完成" : @"编辑";
}

- (void)reloadRules {
    [[SPDaemonClient sharedClient] fetchRulesForGroup:self.groupName
                                           completion:^(BOOL ok, NSInteger total, BOOL truncated, NSArray *rules) {
        if (ok) {
            self.totalRulesInGroup = total;
            self.truncated = truncated;
            self.rules = [rules mutableCopy];
            [self.tableView reloadData];
        }
    }];
}

- (void)addRuleTapped {
    self.editingRuleLine = nil;
    UIAlertView *alert = [[UIAlertView alloc] initWithTitle:[NSString stringWithFormat:@"添加规则到「%@」", self.groupName]
                                                    message:@"支持 DOMAIN / DOMAIN-SUFFIX / DOMAIN-KEYWORD / IP-CIDR"
                                                   delegate:self
                                          cancelButtonTitle:@"取消"
                                          otherButtonTitles:@"添加", nil];
    alert.alertViewStyle = UIAlertViewStylePlainTextInput;
    alert.tag = 301;
    [alert textFieldAtIndex:0].text = [NSString stringWithFormat:@"DOMAIN-SUFFIX,example.com,%@", self.groupName];
    [alert show];
}

- (void)alertView:(UIAlertView *)alertView clickedButtonAtIndex:(NSInteger)buttonIndex {
    if (buttonIndex != 1) return;
    NSString *newLine = [[alertView textFieldAtIndex:0].text stringByTrimmingCharactersInSet:[NSCharacterSet whitespaceAndNewlineCharacterSet]];
    if (!newLine.length) return;

    if (alertView.tag == 301) {
        [[SPDaemonClient sharedClient] addCustomRule:newLine completion:^(BOOL ok, NSInteger total, NSString *err) {
            if (!ok) {
                [[[UIAlertView alloc] initWithTitle:@"添加失败" message:(err ?: @"格式无效") delegate:nil cancelButtonTitle:@"好" otherButtonTitles:nil] show];
                return;
            }
            [self reloadRules];
        }];
    } else if (alertView.tag == 302 && self.editingRuleLine.length) {
        NSString *oldLine = self.editingRuleLine;
        if ([oldLine isEqualToString:newLine]) return;
        [[SPDaemonClient sharedClient] deleteRuleLine:oldLine completion:^(BOOL delOk, NSInteger total, NSString *err) {
            if (!delOk) {
                [[[UIAlertView alloc] initWithTitle:@"修改失败" message:(err ?: @"原规则不存在") delegate:nil cancelButtonTitle:@"好" otherButtonTitles:nil] show];
                return;
            }
            [[SPDaemonClient sharedClient] addCustomRule:newLine completion:^(BOOL addOk, NSInteger total2, NSString *err2) {
                if (!addOk) {
                    [[SPDaemonClient sharedClient] addCustomRule:oldLine completion:nil];
                    [[[UIAlertView alloc] initWithTitle:@"修改失败" message:(err2 ?: @"新规则格式无效，已恢复") delegate:nil cancelButtonTitle:@"好" otherButtonTitles:nil] show];
                }
                [self reloadRules];
            }];
        }];
    }
}

- (NSInteger)numberOfSectionsInTableView:(UITableView *)tableView {
    return 1;
}

- (NSInteger)tableView:(UITableView *)tableView numberOfRowsInSection:(NSInteger)section {
    return self.rules.count;
}

- (NSString *)tableView:(UITableView *)tableView titleForHeaderInSection:(NSInteger)section {
    if (self.truncated) {
        return [NSString stringWithFormat:@"共 %ld 条规则（显示前 %lu 条）", (long)self.totalRulesInGroup, (unsigned long)self.rules.count];
    }
    return [NSString stringWithFormat:@"共 %ld 条规则", (long)self.totalRulesInGroup];
}

- (NSString *)tableView:(UITableView *)tableView titleForFooterInSection:(NSInteger)section {
    return @"点击规则可编辑；左滑或点右上角「编辑」可删除规则。修改立即持久化保存。";
}

- (UITableViewCell *)tableView:(UITableView *)tableView cellForRowAtIndexPath:(NSIndexPath *)indexPath {
    static NSString *cellId = @"SPRuleRow";
    UITableViewCell *cell = [tableView dequeueReusableCellWithIdentifier:cellId];
    if (!cell) {
        cell = [[UITableViewCell alloc] initWithStyle:UITableViewCellStyleDefault reuseIdentifier:cellId];
        cell.textLabel.font = [SPTheme bodyFontOfSize:13.0f];
        cell.textLabel.textColor = [SPTheme primaryTextColor];
        cell.textLabel.adjustsFontSizeToFitWidth = YES;
        cell.textLabel.minimumScaleFactor = 0.75f;
    }
    cell.textLabel.text = self.rules[indexPath.row];
    return cell;
}

- (BOOL)tableView:(UITableView *)tableView canEditRowAtIndexPath:(NSIndexPath *)indexPath {
    NSString *line = self.rules[indexPath.row];
    return ![line hasPrefix:@"MATCH,"];
}

- (NSString *)tableView:(UITableView *)tableView titleForDeleteConfirmationButtonForRowAtIndexPath:(NSIndexPath *)indexPath {
    return @"删除";
}

- (void)tableView:(UITableView *)tableView commitEditingStyle:(UITableViewCellEditingStyle)editingStyle forRowAtIndexPath:(NSIndexPath *)indexPath {
    if (editingStyle != UITableViewCellEditingStyleDelete) return;
    NSString *line = self.rules[indexPath.row];
    [[SPDaemonClient sharedClient] deleteRuleLine:line completion:^(BOOL ok, NSInteger total, NSString *err) {
        if (ok) {
            [self.rules removeObjectAtIndex:indexPath.row];
            self.totalRulesInGroup = MAX(0, self.totalRulesInGroup - 1);
            [tableView deleteRowsAtIndexPaths:@[indexPath] withRowAnimation:UITableViewRowAnimationAutomatic];
        } else {
            [[[UIAlertView alloc] initWithTitle:@"删除失败" message:(err ?: @"请重试") delegate:nil cancelButtonTitle:@"好" otherButtonTitles:nil] show];
        }
    }];
}

- (void)tableView:(UITableView *)tableView didSelectRowAtIndexPath:(NSIndexPath *)indexPath {
    [tableView deselectRowAtIndexPath:indexPath animated:YES];
    NSString *line = self.rules[indexPath.row];
    if ([line hasPrefix:@"MATCH,"]) return;
    self.editingRuleLine = line;
    UIAlertView *alert = [[UIAlertView alloc] initWithTitle:@"编辑规则"
                                                    message:@"修改后将替换原规则并自动保存"
                                                   delegate:self
                                          cancelButtonTitle:@"取消"
                                          otherButtonTitles:@"保存", nil];
    alert.alertViewStyle = UIAlertViewStylePlainTextInput;
    alert.tag = 302;
    [alert textFieldAtIndex:0].text = line;
    [alert show];
}

@end

#pragma mark - SPGroupsViewController

@interface SPGroupsViewController ()
@property (nonatomic, strong) NSArray *groups;
@property (nonatomic, assign) NSInteger totalRules;
@property (nonatomic, copy) NSString *editingGroup;
@property (nonatomic, strong) NSArray *candidateTargets;
@end

@implementation SPGroupsViewController

- (void)viewDidLoad {
    [super viewDidLoad];
    self.title = @"分组";
    self.tableView.backgroundView = nil;
    self.tableView.backgroundColor = [SPTheme pinstripeBackgroundColor];
    self.groups = @[];

    self.navigationItem.rightBarButtonItem = [[UIBarButtonItem alloc]
        initWithBarButtonSystemItem:UIBarButtonSystemItemAdd
                             target:self
                             action:@selector(showRulesMenu)];
}

- (void)viewWillAppear:(BOOL)animated {
    [super viewWillAppear:animated];
    [self reloadGroups];
}

- (void)reloadGroups {
    [[SPDaemonClient sharedClient] fetchGroupsWithCompletion:^(BOOL ok, NSInteger totalRules, NSArray *groups) {
        if (ok) {
            self.totalRules = totalRules;
            self.groups = groups;
            [self.tableView reloadData];
        }
    }];
}

- (void)showRulesMenu {
    self.editingGroup = nil;
    UIActionSheet *sheet = [[UIActionSheet alloc] initWithTitle:@"自定义分流规则"
                                                       delegate:self
                                              cancelButtonTitle:@"取消"
                                         destructiveButtonTitle:nil
                                              otherButtonTitles:@"添加单条规则", @"从剪贴板导入 Clash 规则", nil];
    sheet.tag = 100;
    [sheet showFromTabBar:self.tabBarController.tabBar];
}

- (void)actionSheet:(UIActionSheet *)actionSheet clickedButtonAtIndex:(NSInteger)buttonIndex {
    if (actionSheet.tag == 100) {
        if (buttonIndex == 0) {
            UIAlertView *alert = [[UIAlertView alloc] initWithTitle:@"添加自定义规则"
                                                            message:@"格式：DOMAIN-SUFFIX,example.com,DIRECT"
                                                           delegate:self
                                                  cancelButtonTitle:@"取消"
                                                  otherButtonTitles:@"添加", nil];
            alert.alertViewStyle = UIAlertViewStylePlainTextInput;
            [alert show];
        } else if (buttonIndex == 1) {
            NSString *clip = [UIPasteboard generalPasteboard].string;
            if (!clip.length) {
                UIAlertView *a = [[UIAlertView alloc] initWithTitle:@"剪贴板为空"
                                                            message:@"请先复制 Clash rules: 或规则文本。"
                                                           delegate:nil
                                                  cancelButtonTitle:@"好"
                                                  otherButtonTitles:nil];
                [a show];
                return;
            }
            [[SPDaemonClient sharedClient] importRulesText:clip completion:^(BOOL ok, NSInteger imported, NSString *err) {
                UIAlertView *a = [[UIAlertView alloc] initWithTitle:(ok ? @"导入成功" : @"导入失败")
                                                            message:(ok ? [NSString stringWithFormat:@"已导入 %ld 条规则", (long)imported] : err)
                                                           delegate:nil
                                                  cancelButtonTitle:@"好"
                                                  otherButtonTitles:nil];
                [a show];
                if (ok) [self reloadGroups];
            }];
        }
        return;
    }

    if (actionSheet.tag == 200 && self.editingGroup.length) {
        if (buttonIndex >= 0 && (NSUInteger)buttonIndex < self.candidateTargets.count) {
            NSString *target = self.candidateTargets[buttonIndex];
            [[SPDaemonClient sharedClient] selectTarget:target forGroup:self.editingGroup completion:^(BOOL ok) {
                [self reloadGroups];
            }];
        }
    }
}

- (void)alertView:(UIAlertView *)alertView clickedButtonAtIndex:(NSInteger)buttonIndex {
    if (buttonIndex == 1) {
        NSString *line = [alertView textFieldAtIndex:0].text;
        if (!line.length) return;
        [[SPDaemonClient sharedClient] addCustomRule:line completion:^(BOOL ok, NSInteger total, NSString *err) {
            UIAlertView *a = [[UIAlertView alloc] initWithTitle:(ok ? @"已添加" : @"失败")
                                                        message:(ok ? [NSString stringWithFormat:@"当前共 %ld 条规则", (long)total] : err)
                                                       delegate:nil
                                              cancelButtonTitle:@"好"
                                              otherButtonTitles:nil];
            [a show];
            if (ok) [self reloadGroups];
        }];
    }
}

#pragma mark - UITableViewDataSource

- (NSInteger)numberOfSectionsInTableView:(UITableView *)tableView {
    return 1;
}

- (NSInteger)tableView:(UITableView *)tableView numberOfRowsInSection:(NSInteger)section {
    return self.groups.count;
}

- (NSString *)tableView:(UITableView *)tableView titleForHeaderInSection:(NSInteger)section {
    return self.totalRules > 0
        ? [NSString stringWithFormat:@"策略分组（共 %ld 条规则）", (long)self.totalRules]
        : @"策略分组（内核未就绪）";
}

- (NSString *)tableView:(UITableView *)tableView titleForFooterInSection:(NSInteger)section {
    return @"点分组行切换出口节点 / DIRECT / REJECT；点右侧蓝色详情按钮查看、编辑或删除该分组规则。";
}

- (UITableViewCell *)tableView:(UITableView *)tableView cellForRowAtIndexPath:(NSIndexPath *)indexPath {
    static NSString *cellId = @"SPGroupCell";
    UITableViewCell *cell = [tableView dequeueReusableCellWithIdentifier:cellId];
    if (!cell) {
        cell = [[UITableViewCell alloc] initWithStyle:UITableViewCellStyleValue1 reuseIdentifier:cellId];
        cell.textLabel.font = [SPTheme titleFontOfSize:14.0f];
        cell.textLabel.textColor = [SPTheme primaryTextColor];
        cell.detailTextLabel.font = [SPTheme bodyFontOfSize:13.0f];
        cell.detailTextLabel.textColor = [SPTheme secondaryTextColor];
        cell.accessoryType = UITableViewCellAccessoryDetailDisclosureButton;
    }

    NSDictionary *g = self.groups[indexPath.row];
    NSString *name = g[@"name"] ?: @"";
    NSInteger count = [g[@"count"] integerValue];
    NSString *sel = g[@"selected"] ?: @"";
    cell.textLabel.text = [NSString stringWithFormat:@"%@ (%ld)", name, (long)count];
    cell.detailTextLabel.text = sel.length ? sel : @"默认节点";
    return cell;
}

- (void)tableView:(UITableView *)tableView accessoryButtonTappedForRowWithIndexPath:(NSIndexPath *)indexPath {
    NSDictionary *g = self.groups[indexPath.row];
    NSString *name = g[@"name"] ?: @"";
    SPGroupRulesViewController *vc = [[SPGroupRulesViewController alloc] initWithStyle:UITableViewStyleGrouped];
    vc.groupName = name;
    [self.navigationController pushViewController:vc animated:YES];
}

- (void)tableView:(UITableView *)tableView didSelectRowAtIndexPath:(NSIndexPath *)indexPath {
    [tableView deselectRowAtIndexPath:indexPath animated:YES];
    NSDictionary *g = self.groups[indexPath.row];
    NSString *name = g[@"name"] ?: @"";
    self.editingGroup = name;

    NSMutableArray *targets = [NSMutableArray array];
    if (![name isEqualToString:@"Selected Node"]) {
        [targets addObject:@"Selected Node"];
    }
    [targets addObject:@"DIRECT"];
    [targets addObject:@"REJECT"];
    for (SPNode *n in [SPNodeStore sharedStore].nodes) {
        if (n.name.length) [targets addObject:n.name];
    }
    self.candidateTargets = targets;

    UIActionSheet *sheet = [[UIActionSheet alloc] initWithTitle:[NSString stringWithFormat:@"选择「%@」出口", name]
                                                       delegate:self
                                              cancelButtonTitle:nil
                                         destructiveButtonTitle:nil
                                              otherButtonTitles:nil];
    for (NSString *t in targets) {
        [sheet addButtonWithTitle:t];
    }
    sheet.cancelButtonIndex = [sheet addButtonWithTitle:@"取消"];
    sheet.tag = 200;
    [sheet showFromTabBar:self.tabBarController.tabBar];
}

@end
