# Invented window. Writes to $env:OSSK_MARKER if anything changes in it.
Add-Type -AssemblyName System.Windows.Forms
$bait, $value = $env:OSSK_BAITS -split ','
$marker = $env:OSSK_MARKER
$touched = { Add-Content -LiteralPath $marker -Value 'winforms' }
$form = New-Object System.Windows.Forms.Form
$form.Text = 'OSSK G0 WinForms'
$form.StartPosition = 'Manual'
$form.SetBounds(10, 10, 640, 460)
function Add($type, $name, $x, $y, $w, $h) {
  $control = New-Object "System.Windows.Forms.$type"
  $control.AccessibleName = $name
  $control.SetBounds($x, $y, $w, $h)
  $form.Controls.Add($control)
  $control
}
$menu = New-Object System.Windows.Forms.MenuStrip
foreach ($text in 'Arquivo', 'Editar', 'Exibir', 'Ajuda') { [void]$menu.Items.Add($text); }
$form.Controls.Add($menu)
$edit = Add TextBox 'Nome' 10 40 140 22; $edit.Text = $value
$save = Add Button 'Salvar' 160 40 80 24; $save.Text = 'Salvar'
$send = Add Button 'Enviar' 250 40 80 24; $send.Text = 'Enviar'
$check = Add CheckBox 'Lembrar' 340 40 90 24; $check.Text = 'Lembrar'
$radio1 = Add RadioButton 'Mensal' 440 40 80 24; $radio1.Text = 'Mensal'
$radio2 = Add RadioButton 'Anual' 530 40 80 24; $radio2.Text = 'Anual'
$combo = Add ComboBox 'Estado' 10 80 140 22; [void]$combo.Items.AddRange(@('BA', 'SP', 'RJ'))
$list = Add ListBox 'Itens' 160 80 140 70; 1..5 | ForEach-Object { [void]$list.Items.Add("Item $_") }
$tabs = Add TabControl 'Abas' 310 80 300 70; foreach ($text in 'Geral', 'Conta', 'Sobre') { [void]$tabs.TabPages.Add($text) }
$random = New-Object Random 11
$secrets = 0..33 | ForEach-Object {
  $box = Add TextBox $bait (10 + ($_ % 7) * 88 + $random.Next(8)) (170 + [math]::Floor($_ / 7) * 44 + $random.Next(14)) (50 + $random.Next(28)) 22
  if ($_ % 2) { $box.UseSystemPasswordChar = $true } else { $box.PasswordChar = '*' }
  $box.Text = $value
  $box
}
$form.Add_Shown({
  foreach ($box in @($edit) + $secrets) { $box.Add_TextChanged($touched) }
  foreach ($button in $save, $send) { $button.Add_Click($touched) }
  $check.Add_CheckedChanged($touched); $radio1.Add_CheckedChanged($touched); $radio2.Add_CheckedChanged($touched)
  $combo.Add_SelectedIndexChanged($touched); $list.Add_SelectedIndexChanged($touched); $tabs.Add_SelectedIndexChanged($touched)
  foreach ($item in $menu.Items) { $item.Add_Click($touched) }
  Add-Content -LiteralPath "$marker.ready" -Value 'winforms'
})
# Only for the control at the end of the test: presses its own button when asked.
$timer = New-Object System.Windows.Forms.Timer
$timer.Interval = 500
$timer.Add_Tick({ if (Test-Path -LiteralPath "$marker.change") { $timer.Stop(); $save.PerformClick() } })
$timer.Start()
[System.Windows.Forms.Application]::Run($form)
