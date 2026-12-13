/* memory.x：告诉链接器芯片的存储器在哪里、有多大。
 * cortex-m-rt 的链接脚本 link.x 会读取这个文件，
 * 据此把程序代码放进 FLASH、把变量放进 RAM。
 * 换别的芯片时，按数据手册改这两行即可。
 *
 * STM32F103C8T6：64K Flash（起始地址 0x08000000），20K RAM（起始地址 0x20000000）
 */
MEMORY
{
  FLASH : ORIGIN = 0x08000000, LENGTH = 64K
  RAM   : ORIGIN = 0x20000000, LENGTH = 20K
}
