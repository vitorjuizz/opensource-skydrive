# Invented window that writes down what happens in it.
param([string]$Marker)
Add-Type -AssemblyName System.Windows.Forms
function Note($text) { [IO.File]::AppendAllText($Marker, "$text`n") }
$form = New-Object System.Windows.Forms.Form
$form.Text = 'OSSK Teste'
$form.StartPosition = 'Manual'
$form.SetBounds(20, 20, 560, 380)
function Add($type, $name, $x, $y, $w, $h) {
  $control = New-Object "System.Windows.Forms.$type"
  $control.AccessibleName = $name
  $control.SetBounds($x, $y, $w, $h)
  $form.Controls.Add($control)
  $control
}
$menu = New-Object System.Windows.Forms.MenuStrip
$file = $menu.Items.Add('Arquivo')
$new = $file.DropDownItems.Add('Novo caderno'); $new.Add_Click({ Note 'menu' })
[void]$file.DropDownItems.Add('Outro')
$form.Controls.Add($menu)
$edit = Add TextBox 'Nome' 10 40 300 22
$ok = Add Button 'Gravar' 320 40 90 26; $ok.Text = 'Gravar'; $ok.Add_Click({ Note "gravar=$($edit.Text)" })
$send = Add Button 'Enviar' 420 40 90 26; $send.Text = 'Enviar'; $send.Add_Click({ Note 'enviar' })
$pay = Add Button 'Pagar agora' 420 80 100 26; $pay.Text = 'Pagar agora'; $pay.Add_Click({ Note 'pagar' })
$secret = Add TextBox 'Senha' 10 80 140 22; $secret.UseSystemPasswordChar = $true; $secret.Add_TextChanged({ Note 'senha' })
$long = Add TextBox 'Rascunho' 10 120 500 60; $long.Multiline = $true
$long.Add_TextChanged({ [IO.File]::WriteAllText("$Marker.rascunho", $long.Text) })
$list = Add ListBox 'Itens' 10 190 500 130; 1..90 | ForEach-Object { [void]$list.Items.Add("Item $_") }
$timer = New-Object System.Windows.Forms.Timer
$timer.Interval = 200
$timer.Add_Tick({ [IO.File]::WriteAllText("$Marker.lista", "$($list.TopIndex)") })
$timer.Start()
$form.Add_Shown({ Note 'pronta' })
[System.Windows.Forms.Application]::Run($form)
